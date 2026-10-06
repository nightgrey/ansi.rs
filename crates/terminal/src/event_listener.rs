//! Terminal input decoding.
//!
//! [`EventListener`] owns the input side of the terminal and turns raw bytes
//! into [`Event`]s. It polls the tty together with a `SIGWINCH` signal pipe, so
//! window resizes arrive as [`Event::Resize`] alongside keys and mouse input.
//! Input is decoded with a streaming [`Decoder`], which means a sequence split
//! across reads is reassembled before it is emitted.

use crate::ops::TerminalOps;
use crate::{TtyRaw, tty_raw};
use ansi::{Decoder, Event, Resize};
use polling::{Event as PollingEvent, Events as PollingEvents, Poller};
use signal_hook::SigId;
use signal_hook::low_level::pipe;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{self, Read};
use std::ops::Deref;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, OnceLock, ReentrantLock, ReentrantLockGuard};
use std::time::{Duration, Instant};

/// Poll-based TTY + SIGWINCH listener: owns the input side of the
/// terminal and turns raw bytes into [`Event`]s via a streaming
/// [`Decoder`].
///
/// # Examples
///
/// ```rust ignore
/// use ansi::{Event, Key, KeyEventKind, Meta};
///
/// fn main() -> io::Result<()> {
///     let mut listener = EventListener::new()?;
///     println!("listening — press q or Ctrl+C to quit\r");
///
///     loop {
///         let event = listener.read()?;
///         println!("{event:?}\r");
///
///         if let Event::Key(k) = &event
///             && k.kind == KeyEventKind::Down
///         {
///             match k.key {
///                 Key::Char('q') if k.meta.is_empty() => return Ok(()),
///                 Key::Char('c') if k.meta.contains(Meta::Ctrl) => return Ok(()),
///                 _ => {}
///             }
///         }
///     }
/// }
/// ```
#[derive(Debug)]
pub struct EventListener {
    poller: Arc<Poller>,
    polling_events: PollingEvents,
    tty: TtyRaw,
    signals: UnixStream,
    /// Undone on drop — the handler and its write-end otherwise outlive
    /// this listener, one leaked registration per instance.
    sig_id: SigId,
    queue: VecDeque<Event>,
    decoder: Decoder,
    /// When a held-back tail becomes final ([`ESCAPE_GRACE`] after the
    /// read that produced it) and is decoded eagerly.
    flush_at: Option<Instant>,
    /// The TTY hit EOF (hangup): once the queue drains, reads fail
    /// instead of blocking forever. The fd is never re-armed, so a
    /// hung-up TTY can't busy-loop the poller either.
    closed: bool,
}

impl EventListener {
    /// How long a tail that ends mid-sequence (most often a lone ESC — the
    /// user's Escape key) is held back waiting for its continuation before it
    /// is decoded as final input. Terminals write escape sequences atomically,
    /// so a split only ever comes from a slow transport (SSH, a saturated
    /// PTY); the grace period is imperceptible on an Escape press but long
    /// enough for a straggling continuation to arrive.
    const ESCAPE_TIMEOUT: Duration = Duration::from_millis(50);
    const TTY: usize = 1;
    const SIGWINCH: usize = 2;

    /// Creates a listener for the controlling terminal.
    ///
    /// This puts the tty into non-blocking mode and registers a `SIGWINCH`
    /// handler; the registration is undone when the listener is dropped.
    pub fn new() -> io::Result<Self> {
        let poller = Poller::new()?;

        let tty = tty_raw();
        tty.set_non_blocking(true)?;

        // SIGWINCH
        let (signals, signals_tx) = UnixStream::pair()?;
        signals.set_nonblocking(true)?;

        let sig_id = pipe::register_raw(
            signal_hook::consts::signal::SIGWINCH,
            signals_tx.as_fd().try_clone_to_owned()?,
        )?;
        drop(signals_tx);

        unsafe {
            poller.add(&tty, PollingEvent::readable(Self::TTY))?;
            poller.add(&signals, PollingEvent::readable(Self::SIGWINCH))?;
        }

        Ok(Self {
            poller: Arc::new(poller),
            tty,
            signals,
            sig_id,
            decoder: Decoder::new(),
            polling_events: PollingEvents::new(),
            queue: Default::default(),
            flush_at: None,
            closed: false,
        })
    }

    /// Wait for events up to `timeout` (`None` blocks indefinitely).
    /// Returns `Ok(true)` if events are ready; `Ok(false)` on timeout or
    /// a [`Waker`] wake-up. Once the TTY has hung up and every decoded
    /// event has been drained, returns [`io::ErrorKind::UnexpectedEof`].
    pub fn poll(&mut self, timeout: Option<Duration>) -> io::Result<bool> {
        // Drain already-parsed events first.
        if !self.queue.is_empty() {
            return Ok(true);
        }
        if self.closed {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        let deadline = timeout.map(|t| Instant::now() + t);
        loop {
            // While a tail is held back, don't out-wait its grace period.
            let wait = match (until(deadline), until(self.flush_at)) {
                (Some(user), Some(grace)) => Some(user.min(grace)),
                (user, grace) => user.or(grace),
            };

            self.polling_events.clear();
            self.poller.wait(&mut self.polling_events, wait)?;

            let (mut tty, mut winch) = (false, false);
            for event in self.polling_events.iter() {
                tty |= event.key == Self::TTY;
                winch |= event.key == Self::SIGWINCH;
            }
            // The poller is one-shot: delivering an event drops the fd's
            // interest, so re-arm after handling or the next wait blocks
            // forever. A hung-up TTY stays disarmed — readable-at-EOF
            // would otherwise wake the poller in a busy loop.
            if tty {
                self.drain_tty()?;
                if !self.closed {
                    self.poller.modify(&self.tty, PollingEvent::readable(Self::TTY))?;
                }
            }
            if winch {
                self.drain_sigwinch()?;
                self.poller
                    .modify(&self.signals, PollingEvent::readable(Self::SIGWINCH))?;
            }

            if !self.queue.is_empty() {
                return Ok(true);
            }
            if self.closed {
                return Err(io::ErrorKind::UnexpectedEof.into());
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
            if expired || self.polling_events.is_empty() {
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

    /// Block until an event is available, or until `timeout` elapses
    /// (`None` blocks indefinitely). Only the timeout returns `None`:
    /// spurious wake-ups ([`Waker`], a grace flush that decoded nothing)
    /// re-enter the wait with the remaining time, so a wake can't be
    /// mistaken for a timeout.
    pub fn read_until(&mut self, timeout: Option<Duration>) -> io::Result<Option<Event>> {
        let deadline = timeout.map(|t| Instant::now() + t);
        loop {
            if let Some(e) = self.queue.pop_front() {
                return Ok(Some(e));
            }
            if !self.poll(until(deadline))? && deadline.is_some_and(|d| Instant::now() >= d) {
                return Ok(None);
            }
        }
    }


    /// A handle that wakes [`poll`](Self::poll) from another thread.
    #[must_use]
    pub fn waker(&self) -> Waker {
        Waker(self.poller.clone())
    }

    /// Drains the TTY without blocking, decoding as much as possible; a
    /// tail that ends mid-sequence stays in the decoder with its grace
    /// deadline armed.
    fn drain_tty(&mut self) -> io::Result<()> {
        let mut buf = [0u8; 1024];
        let mut received = false;
        loop {
            match self.tty.read(&mut buf) {
                // A non-blocking read returning 0 is EOF, not "no data"
                // (that's `WouldBlock`): the TTY hung up.
                Ok(0) => {
                    self.closed = true;
                    break;
                }
                Ok(n) => {
                    received = true;
                    self.decoder.feed(&buf[..n]);
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }

        // After EOF no continuation can ever arrive, so a held-back tail
        // is final input right now — no grace period.
        let more = !self.closed;
        while let Some(event) = self.decoder.decode(more) {
            self.queue.push_back(event);
        }
        if self.closed {
            self.flush_at = None;
        } else if received {
            // Only a read that actually delivered bytes re-arms the grace
            // deadline; a spurious wake must not extend a pending hold.
            self.flush_at = self
                .decoder
                .has_pending()
                .then(|| Instant::now() + Self::ESCAPE_TIMEOUT);
        }
        Ok(())
    }

    fn drain_sigwinch(&mut self) -> io::Result<()> {
        // Drain the pipe (consume the byte that was written).
        let mut buf = [0u8; 16];
        while let Ok(n) = self.signals.read(&mut buf) {
            if n == 0 {
                break;
            }
        }

        if let Ok(size) = self.tty.size() {
            self.queue.push_back(Event::Resize(Resize::Cell {
                width: size.width,
                height: size.height,
            }));
        }

        Ok(())
    }
}

impl Drop for EventListener {
    fn drop(&mut self) {
        // The handler holds its own clone of the pipe's write end; without
        // this, every `EventListener` ever constructed keeps a registration (and
        // an fd) alive for the rest of the process.
        signal_hook::low_level::unregister(self.sig_id);
    }
}

/// Time remaining until `at`, saturating at zero; `None` if unbounded.
fn until(at: Option<Instant>) -> Option<Duration> {
    at.map(|at| at.saturating_duration_since(Instant::now()))
}

// Iterator ergonomics: non-blocking, "give me an event if you have one now"
impl Iterator for EventListener {
    type Item = io::Result<Event>;

    fn next(&mut self) -> Option<Self::Item> {
        // A hung-up TTY is terminal: surface the last error once, then end the
        // stream instead of yielding `UnexpectedEof` forever.
        if self.closed && self.queue.is_empty() {
            return None;
        }
        match self.poll(Some(Duration::ZERO)) {
            Ok(true) => self.queue.pop_front().map(Ok),
            Ok(false) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

/// Wakes a [`EventListener`] blocked in [`poll`](EventListener::poll)/
/// [`read`](EventListener::read) from another thread, making `poll` return
/// even though no terminal event arrived. The seam for injecting
/// app-level messages: put the message somewhere, then `wake()`.
#[derive(Clone)]
pub struct Waker(Arc<Poller>);

impl Waker {
    /// Wakes the listener this handle was obtained from.
    pub fn wake(&self) -> io::Result<()> {
        self.0.notify()
    }
}
