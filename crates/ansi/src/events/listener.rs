use crate::events::Event;
use filedescriptor::FileDescriptor;
use geometry::Size;
use polling::{Event as PollingEvent, Events as PollingEvents, Poller};
use rustix::termios::isatty;
use signal_hook::low_level::pipe;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::{Duration, Instant};
use crate::Decoder;

const TTY: usize = 1;
const SIGWINCH: usize = 2;

/// How long a tail that ends mid-sequence (most often a lone ESC — the
/// user's Escape key) is held back waiting for its continuation before it
/// is decoded as final input. Terminals write escape sequences atomically,
/// so a split only ever comes from a slow transport (SSH, a saturated
/// PTY); the grace period is imperceptible on an Escape press but long
/// enough for a straggling continuation to arrive.
const ESCAPE_GRACE: Duration = Duration::from_millis(50);

/// Wakes a [`EventListener`] blocked in [`poll`](EventListener::poll)/
/// [`read`](EventListener::read) from another thread, making `poll` return
/// even though no terminal event arrived. The seam for injecting
/// app-level messages: put the message somewhere, then `wake()`.
#[derive(Clone)]
pub struct Waker(Arc<Poller>);

impl Waker {
    pub fn wake(&self) -> io::Result<()> {
        self.0.notify()
    }
}

/// Poll-based TTY + SIGWINCH listener: owns the input side of the
/// terminal and turns raw bytes into [`Event`]s via a streaming
/// [`Decoder`].
/// 
/// # Examples
/// 
/// ```rust ignore
/// fn main() -> io::Result<()> {
///     let mut listener = EventListener::new()?;
///     println!("listening — press q or Ctrl+C to quit\r");
/// 
///     loop {
///         let event = listener.read()?;
///         println!("{event:?}");
/// 
///         if let Event::Key(k) = &event
///             && k.kind == KeyEventKind::Down
///             && matches!(
///                 (&k.code, k.meta),
///                 (Key::Char('q'), Meta::None) | (Key::Char('c'), Meta::Ctrl)
///             )
///         {
///             return Ok(());
///         }
///     }
/// }
/// ```
pub struct EventListener {
    poller: Arc<Poller>,
    events: PollingEvents,
    tty: FileDescriptor,
    signals: UnixStream,
    queue: VecDeque<Event>,
    decoder: Decoder,
    /// When a held-back tail becomes final ([`ESCAPE_GRACE`] after the
    /// read that produced it) and is decoded eagerly.
    flush_at: Option<Instant>,
}

impl EventListener {
    pub fn new() -> io::Result<Self> {
        let stdin = rustix::stdio::stdin();
        let poller = Poller::new()?;

        // TTY
        let mut tty = FileDescriptor::new(if isatty(stdin) {
            stdin.as_raw_fd()
        } else {
            let dev_tty = File::options().read(true).write(true).open("/dev/tty")?;
            dev_tty.as_raw_fd()
        });
        tty.set_non_blocking(true)
            .map_err(|_| io::ErrorKind::WouldBlock)?;

        // SIGWINCH
        let (signals, signals_tx) = UnixStream::pair()?;
        signals.set_nonblocking(true)?;

        pipe::register_raw(
            signal_hook::consts::signal::SIGWINCH,
            signals_tx.as_fd().try_clone_to_owned()?,
        )?;
        drop(signals_tx);

        unsafe {
            poller.add(&tty, PollingEvent::readable(TTY))?;
            poller.add(&signals, PollingEvent::readable(SIGWINCH))?;
        }

        Ok(Self {
            poller: Arc::new(poller),
            tty,
            signals,
            decoder: Decoder::new(),
            events: PollingEvents::new(),
            queue: Default::default(),
            flush_at: None,
        })
    }

    /// A handle that wakes [`poll`](Self::poll) from another thread.
    #[must_use]
    pub fn waker(&self) -> Waker {
        Waker(self.poller.clone())
    }

    /// Wait for events up to `timeout` (`None` blocks indefinitely).
    /// Returns `Ok(true)` if events are ready; `Ok(false)` on timeout or
    /// a [`Waker`] wake-up.
    pub fn poll(&mut self, timeout: Option<Duration>) -> io::Result<bool> {
        // Drain already-parsed events first.
        if !self.queue.is_empty() {
            return Ok(true);
        }

        let deadline = timeout.map(|t| Instant::now() + t);
        loop {
            // While a tail is held back, don't out-wait its grace period.
            let wait = match (until(deadline), until(self.flush_at)) {
                (Some(user), Some(grace)) => Some(user.min(grace)),
                (user, grace) => user.or(grace),
            };

            self.events.clear();
            self.poller.wait(&mut self.events, wait)?;

            let (mut tty, mut winch) = (false, false);
            for ev in self.events.iter() {
                tty |= ev.key == TTY;
                winch |= ev.key == SIGWINCH;
            }
            // The poller is one-shot: delivering an event drops the fd's
            // interest, so re-arm after handling or the next wait blocks
            // forever.
            if tty {
                self.read_tty()?;
                self.poller
                    .modify(fd(&self.tty), PollingEvent::readable(TTY))?;
            }
            if winch {
                self.read_winch()?;
                self.poller
                    .modify(&self.signals, PollingEvent::readable(SIGWINCH))?;
            }

            if !self.queue.is_empty() {
                return Ok(true);
            }

            // The grace period expired without a continuation: the
            // held-back tail is final input (a lone ESC becomes the
            // Escape key).
            if self.flush_at.is_some_and(|at| Instant::now() >= at) {
                self.flush_at = None;
                while let Some(event) = self.decoder.decode(false) {
                    self.queue.push_back(event);
                }
                if !self.queue.is_empty() {
                    return Ok(true);
                }
            }

            // Timed out, or a wake-up with no fd events (a Waker, or a
            // grace expiry that flushed nothing): hand control back to
            // the caller. Callers treat `false` like a spurious condvar
            // wake — an armed grace deadline stays armed for re-polls.
            let expired = deadline.is_some_and(|d| Instant::now() >= d);
            if expired || self.events.is_empty() {
                return Ok(false);
            }
        }
    }

    /// Block until an event is available.
    pub fn read(&mut self) -> io::Result<Event> {
        loop {
            if let Some(e) = self.queue.pop_front() {
                return Ok(e);
            }
            self.poll(None)?;
        }
    }

    /// Drains the TTY without blocking, decoding as much as possible; a
    /// tail that ends mid-sequence stays in the decoder with its grace
    /// deadline armed.
    fn read_tty(&mut self) -> io::Result<()> {
        let mut buf = [0u8; 1024];
        loop {
            match self.tty.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => self.decoder.feed(&buf[..n]),
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }

        while let Some(event) = self.decoder.decode(true) {
            self.queue.push_back(event);
        }
        self.flush_at = self
            .decoder
            .has_pending()
            .then(|| Instant::now() + ESCAPE_GRACE);
        Ok(())
    }

    fn read_winch(&mut self) -> io::Result<()> {
        // Drain the pipe (consume the byte that was written).
        let mut buf = [0u8; 16];
        while let Ok(n) = self.signals.read(&mut buf) {
            if n == 0 {
                break;
            }
        }

        let size = rustix::termios::tcgetwinsize(&self.tty)?;
        self.queue
            .push_back(Event::Resize(Size::new(size.ws_col, size.ws_row)));
        Ok(())
    }
}

/// Time remaining until `at`, saturating at zero; `None` if unbounded.
fn until(at: Option<Instant>) -> Option<Duration> {
    at.map(|at| at.saturating_duration_since(Instant::now()))
}

/// A borrowed fd for [`Poller::modify`] — [`FileDescriptor`] exposes only
/// the raw fd. The fd is owned by the listener and outlives the borrow.
fn fd(tty: &FileDescriptor) -> std::os::fd::BorrowedFd<'_> {
    unsafe { std::os::fd::BorrowedFd::borrow_raw(tty.as_raw_fd()) }
}

// Iterator ergonomics: non-blocking, "give me an event if you have one now"
impl Iterator for EventListener {
    type Item = io::Result<Event>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.poll(Some(Duration::ZERO)) {
            Ok(true) => self.queue.pop_front().map(Ok),
            Ok(false) => None,
            Err(e) => Some(Err(e)),
        }
    }
}
