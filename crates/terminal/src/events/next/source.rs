use rustix::{
    event::{eventfd, poll, EventfdFlags, PollFd, PollFlags, Timespec},
    fs::{open, Mode, OFlags},
    io::{read, write, Errno},
    termios::tcgetwinsize,
};
use signal_hook::{consts::SIGWINCH, low_level::{pipe, unregister}, SigId};
use std::{io, os::{fd::OwnedFd}, sync::Arc, time::{Duration, Instant}};
use std::fmt::{Debug, Formatter};
use std::io::Read;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, RawFd};
use std::os::unix::net::UnixStream;
use derive_more::{Deref, DerefMut};
use filedescriptor::{FileDescriptor, Pipe};
use rustix::io::{fcntl_getfd, fcntl_setfd, FdFlags};
use geometry::Size;
use utils::bit;
use crate::{FdOps, TtyRaw};
use crate::events::set_nonblocking_and_cloexec;
use crate::pty::PtyRaw;

#[bit(3)]
struct Ready { tty: bool, sigwinch: bool, wake: bool }
impl Default for Ready {
    fn default() -> Self {
        Ready::empty()
    }
}
pub struct Source {
    fd: OwnedFd,
    signals: Signals,
    wake: Arc<OwnedFd>,
}

impl Source {
    pub fn try_new() -> io::Result<Self> {
        #[cfg(not(test))]
        let fd = {
            // Prefer a *private* description of the controlling terminal: it is
            // switched to non-blocking, which must not be visible to `stdin` or
            // `stdout`, and it should be the only handle draining the input
            // queue the poller watches.
            open("/dev/tty", OFlags::RDWR | OFlags::NONBLOCK | OFlags::CLOEXEC, Mode::empty())?
        };
        #[cfg(test)]
        let fd = PtyRaw::try_new()?.try_clone_to_owned()?;

        Self::try_with(fd)
    }
    
    pub fn try_with(fd: OwnedFd) -> io::Result<Self> {
        // Own open file description: O_NONBLOCK stays invisible to stdin/stdout.

        let signals = Signals::new()?;
        let wake = eventfd(0, EventfdFlags::NONBLOCK | EventfdFlags::CLOEXEC)?;

        Ok(Self { fd, signals, wake: Arc::new(wake) })
    }

    pub fn waker(&self) -> Waker { Waker(self.wake.clone()) }

    /// One `poll(2)` over three fds. Past deadline => zero timeout.
    /// EINTR => empty `Ready` (the caller's loop re-checks everything).
    pub(crate) fn wait(&self, until: Option<Instant>) -> io::Result<Ready> {
        let mut fds = [
            PollFd::new(&self.fd, PollFlags::IN),
            PollFd::new(&self.signals, PollFlags::IN),
            PollFd::new(&*self.wake, PollFlags::IN),
        ];

        match poll(&mut fds, until.map(|u| {
            let d = u.saturating_duration_since(Instant::now());
            Timespec { tv_sec: d.as_secs() as _, tv_nsec: d.subsec_nanos() as _ }
        }).as_ref()) {
            Ok(_) => {}
            Err(Errno::INTR) => return Ok(Ready::default()),
            Err(e) => return Err(e.into()),
        }
        // HUP/ERR count as readable so `read` surfaces the EIO / 0-byte EOF.
        Ok(Ready::new(
            fds[0].revents().intersects(PollFlags::IN | PollFlags::HUP | PollFlags::ERR),
            fds[1].revents().intersects(PollFlags::IN),
            fds[2].revents().intersects(PollFlags::IN),
        ))
    }

    pub fn fill(&self, buf: &mut [u8]) -> io::Result<Option<usize>> {
        loop {
            return match read(&self.fd, &mut *buf) {
                Ok(0) | Err(Errno::IO) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => return Ok(Some(n)),
                Err(Errno::INTR) => continue,
                Err(Errno::AGAIN) => return Ok(None),
                Err(e) => return Err(e.into()),
            };
        }
    }

    /// True if at least one SIGWINCH was pending; a burst collapses to one.
    pub(crate) fn drain_sig(&self) -> io::Result<bool> {
        let mut b = [0u8; 64];
        let mut any = false;
        loop {
            match read(&self.signals, &mut b) {
                Ok(0) | Err(Errno::AGAIN) => return Ok(any),
                Ok(_) => any = true,
                Err(Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }

    pub(crate) fn drain_wake(&self) -> io::Result<()> {
        let mut b = [0u8; 8];
        match read(&*self.wake, &mut b) { // eventfd read resets the counter
            Ok(_) | Err(Errno::AGAIN) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    pub(crate) fn size(&self) -> io::Result<Size> {
        let ws = tcgetwinsize(&self.fd)?;
        Ok(Size::new(ws.ws_col, ws.ws_row))
    }
}

#[derive(Deref, DerefMut)]
pub(crate) struct Signals {
    #[deref]
    #[deref_mut]
    read: UnixStream,
    id: SigId,
}

impl Signals {
    pub fn new() -> io::Result<Self> {
        let (read, write) = UnixStream::pair()?;
        read.set_nonblocking(true)?;
        write.set_nonblocking(true)?;

        Ok(Self { read, id: pipe::register(SIGWINCH, write)? })
    }

    /// Drain the pipe without blocking. True if at least one SIGWINCH was
    /// delivered since the last drain (a burst coalesces into one `true`).
    pub fn drain(&self) -> io::Result<bool> {
        let mut buf = [0u8; 64];
        let mut any = false;
        loop {
            match read(&self, &mut buf) {
                Ok(0) | Err(Errno::AGAIN) => return Ok(any),
                Ok(_) => any = true,
                Err(Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

impl Drop for Signals {
    fn drop(&mut self) { unregister(self.id); }
}

impl AsFd for Signals {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.read.as_fd()
    }
}

impl AsRawFd for Signals {
    fn as_raw_fd(&self) -> RawFd {
        self.read.as_raw_fd()
    }
}

impl Read for Signals {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Read::read(&mut self.read, buf)
    }
}
impl Debug for Signals {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Signals").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Waker(Arc<OwnedFd>);

impl Waker {
    /// Lock-free, callable from any thread. Wakes coalesce; a wake while nobody
    /// is polling makes the *next* poll return `Ok(None)` once.
    pub fn wake(&self) -> io::Result<()> {
        match write(&*self.0, &1u64.to_ne_bytes()) {
            Ok(_) | Err(Errno::AGAIN) => Ok(()), // AGAIN = counter full = already readable
            Err(e) => Err(e.into()),
        }
    }
}
