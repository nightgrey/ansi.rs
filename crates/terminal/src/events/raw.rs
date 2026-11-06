use super::*;
use crate::pty::PtyRaw;
use crate::{FdOps, TtyRaw};
use filedescriptor::{
    AsRawFileDescriptor, FileDescriptor, FromRawFileDescriptor, IntoRawFileDescriptor,
};
use geometry::Size;
use polling::{AsSource, Event, Events, PollMode, Poller};
use rustix::termios::{Winsize, tcgetwinsize};
use signal_hook::consts::SIGWINCH;
use std::fmt::Debug;
use std::io;
use std::io::Read;
use std::os::fd::{AsFd, FromRawFd, IntoRawFd, OwnedFd};
use std::os::unix::io::AsRawFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const BYTES_EVENT_KEY: usize = 0;
const RESIZE_EVENT_KEY: usize = 1;

const BYTES_EVENT: Event = Event::readable(BYTES_EVENT_KEY);
const RESIZE_EVENT: Event = Event::readable(RESIZE_EVENT_KEY);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum RawEvent<'a> {
    Bytes(&'a [u8]),
    Resize(Size),
    Notify,
}

impl PartialEq<[u8]> for RawEvent<'_> {
    fn eq(&self, other: &[u8]) -> bool {
        match self {
            RawEvent::Bytes(bytes) => bytes.eq(&other),
            _ => false,
        }
    }
}

impl PartialEq<RawEvent<'_>> for &[u8] {
    fn eq(&self, other: &RawEvent<'_>) -> bool {
        match other {
            RawEvent::Bytes(bytes) => bytes.eq(self),
            _ => false,
        }
    }
}
impl<const N: usize> PartialEq<[u8; N]> for RawEvent<'_> {
    fn eq(&self, other: &[u8; N]) -> bool {
        match self {
            RawEvent::Bytes(bytes) => bytes.eq(other),
            _ => false,
        }
    }
}

impl<const N: usize> PartialEq<RawEvent<'_>> for [u8; N] {
    fn eq(&self, other: &RawEvent<'_>) -> bool {
        match other {
            RawEvent::Bytes(bytes) => other.eq(self),
            _ => false,
        }
    }
}

impl PartialEq<Size> for RawEvent<'_> {
    fn eq(&self, other: &Size) -> bool {
        match self {
            RawEvent::Resize(rect) => rect.eq(other),
            _ => false,
        }
    }
}
#[derive(Debug)]
pub struct RawEventSource {
    pub(crate) fd: FileDescriptor,
    pub(crate) buf: Box<[u8]>,
    pub(crate) signals: Signals,

    poller: Arc<Poller>,
    events: Events,

    pending_resize: bool,
    woken: Arc<AtomicBool>,
}

impl RawEventSource {
    pub fn try_new() -> io::Result<Self> {
        #[cfg(not(test))]
        let fd = {
            // Prefer a *private* description of the controlling terminal: it is
            // switched to non-blocking, which must not be visible to `stdin` or
            // `stdout`, and it should be the only handle draining the input
            // queue the poller watches.
            match TtyRaw::try_open() {
                Ok(tty) => {
                    let fd = tty.try_clone_to_owned()?;
                    set_nonblocking_and_cloexec(&fd)?;
                    fd
                }
                // Fallback: a duplicate of a shared description, whose flags we
                // must not touch. `read_complete` copes with a blocking fd as
                // long as we are the only reader.
                Err(_) => TtyRaw::try_new()?.try_clone_to_owned()?,
            }
        };
        #[cfg(test)]
        let fd = PtyRaw::try_new()?.try_clone_to_owned()?;

        Self::try_with(fd)
    }
    pub fn try_with(fd: OwnedFd) -> io::Result<Self> {
        let fd = FileDescriptor::new(fd);
        // 1. Setup
        let poller = Poller::new()?;
        let events = Events::new();
        let signals = Signals::new()?;

        // 2. Mode, signals, polling, events
        unsafe {
            // Level-triggered: no re-arming, and anything we choose not to read
            // this round is reported again next round. That is what makes the
            // fairness logic in `poll` stateless.
            // SAFETY: both fds are owned by `self` and deleted in Drop before closing.
            poller.add_with_mode(&fd, BYTES_EVENT, PollMode::Level)?;
            poller.add_with_mode(&signals, RESIZE_EVENT, PollMode::Level)?;
        };

        Ok(Self {
            fd,
            signals,
            buf: vec![0; 4096].into_boxed_slice(),
            poller: Arc::new(poller),
            woken: Arc::new(AtomicBool::new(false)),
            pending_resize: false,
            events,
        })
    }

    pub fn waker(&self) -> Waker {
        Waker {
            poller: self.poller.clone(),
            flag: self.woken.clone(),
        }
    }

    pub fn poll(&mut self, timeout: Option<Duration>) -> io::Result<Option<RawEvent<'_>>> {
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        self.poll_until(deadline)
    }

    /// [`poll`](Self::poll) with an absolute deadline; `None` blocks forever.
    pub fn poll_until(&mut self, deadline: Option<Instant>) -> io::Result<Option<RawEvent<'_>>> {
        Ok(match self.step_until(deadline)? {
            Step::Bytes(n) => Some(RawEvent::Bytes(&self.buf[..n])),
            Step::Resize(ws) => Some(RawEvent::Resize(Size::new(ws.ws_col, ws.ws_row))),
            Step::Notify => Some(RawEvent::Notify),
            Step::Idle => None,
        })
    }

    pub(crate) fn step_until(&mut self, deadline: Option<Instant>) -> io::Result<Step> {
        // Owed from a previous call (a wake whose notify was consumed, or a
        // resize that lost a tie to bytes): deliver before blocking.
        if let Some(step) = self.pending()? {
            return Ok(step);
        }

        // `polling` keeps the `Events` as-is when another thread is already
        // waiting on this poller, so clear it first rather than trusting the
        // wait to do it.
        self.events.clear();
        let waited = match deadline {
            // Absolute deadline: one clock read inside `polling`, no drift from
            // re-deriving the timeout on every wake.
            Some(deadline) => self.poller.wait_deadline(&mut self.events, deadline),
            None => self.poller.wait(&mut self.events, None),
        };
        match waited {
            Ok(_) => {}
            // `polling` retries `EINTR` internally; treat any that escapes as
            // a wake-up with nothing to report, never as an error.
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(Step::Idle),
            Err(e) => return Err(e),
        }

        let (mut bytes, mut resize) = (false, false);
        for ev in self.events.iter() {
            match ev.key {
                BYTES_EVENT_KEY => bytes = true,
                RESIZE_EVENT_KEY => resize = true,
                _ => {}
            }
        }

        // Signals only set a dirty bit. Policy: bytes first, then owed
        // wake/resize. Each source gets a turn per wake, so none starves,
        // and a SIGWINCH burst coalesces into one resize.
        if resize && self.signals.drain()? {
            self.pending_resize = true;
        }
        if bytes {
            if let Some(n) = read_complete(&self.fd, &mut self.buf)? {
                return Ok(Step::Bytes(n));
            }
        }
        Ok(self.pending()?.unwrap_or(Step::Idle))
    }

    /// Wake flag first (a notify may have been consumed by an earlier wait,
    /// so the flag is the only trace), then pending resize.
    fn pending(&mut self) -> io::Result<Option<Step>> {
        if self.woken.swap(false, Ordering::SeqCst) {
            return Ok(Some(Step::Notify));
        }
        if self.pending_resize {
            let ws = (tcgetwinsize(&self.fd)?);
            self.pending_resize = false; // only after success: an error keeps it owed
            return Ok(Some(Step::Resize(ws)));
        }
        Ok(None)
    }
}

impl Drop for RawEventSource {
    fn drop(&mut self) {
        // Deregister from the poller while the fds are still open. The signal
        // handler is unregistered in `Signals::drop`, before its fds close.

        let _ = self.poller.delete(&self.fd);
        let _ = self.poller.delete(&self.signals);
    }
}

/// Internal, borrow-free result of one poll step. Keeping the borrow of
/// `buf` out of the control flow avoids conditional-return borrow errors.
enum Step {
    Bytes(usize),
    Resize(Winsize),
    Notify,
    Idle,
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::thread::{sleep, spawn};

    use rustix::termios::tcsetwinsize;
    use serial_test::serial;
    use signal_hook::low_level::raise;

    use super::*;
    use crate::pty::*;

    const SHORT: Duration = Duration::from_millis(50);

    #[test]
    #[serial]
    fn raw_bytes() -> io::Result<()> {
        let mut pty = pty();
        let mut source = RawEventSource::try_new()?;

        pty.write_all(b"\x1b")?;
        assert_eq!(source.poll(None)?, Some(RawEvent::Bytes(b"\x1b")));
        pty.write_all(b"[A")?;
        assert_eq!(source.poll(None)?, Some(RawEvent::Bytes(b"[A")));
        Ok(())
    }

    #[test]
    #[serial]
    fn raw_resizes() -> io::Result<()> {
        let mut pty = pty();
        let mut source = RawEventSource::try_new()?;

        tcsetwinsize(
            &pty,
            Winsize {
                ws_row: 21,
                ws_col: 55,
                ws_xpixel: 11,
                ws_ypixel: 2,
            },
        )?;
        raise(SIGWINCH)?;

        assert_eq!(
            source.poll(None)?,
            Some(RawEvent::Resize(Size {
                width: 55,
                height: 21
            }))
        );
        Ok(())
    }

    #[test]
    #[serial]
    fn pure_resize_wake_does_not_read_tty() -> io::Result<()> {
        let mut pty = pty();
        let mut source = RawEventSource::try_new()?;

        raise(SIGWINCH)?;
        assert!(matches!(
            source.poll(Some(SHORT))?,
            Some(RawEvent::Resize(_))
        ));
        assert_eq!(source.poll(Some(Duration::ZERO))?, None);
        Ok(())
    }

    #[test]
    #[serial]
    fn waker_interrupts_blocking_poll() -> io::Result<()> {
        let mut pty = pty();
        let mut source = RawEventSource::try_new()?;

        let waker = source.waker();

        let t = spawn(move || {
            sleep(SHORT);
            waker.wake().unwrap();
        });
        assert_eq!(source.poll(None)?, Some(RawEvent::Notify));
        t.join().unwrap();
        Ok(())
    }

    #[test]
    #[serial]
    fn errors_at_eof() -> io::Result<()> {
        let mut pty = PtyRaw::try_open()?;
        let mut source = RawEventSource::try_with(pty.try_clone_to_owned()?)?;

        drop(pty);
        assert!(source.poll(None).is_err());
        Ok(())
    }
}
