use derive_more::{Deref, DerefMut};
use filedescriptor::Pipe;
use polling::Poller;
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use rustix::io::{Errno, FdFlags, fcntl_getfd, fcntl_setfd, read};
use signal_hook::SigId;
use signal_hook::consts::SIGWINCH;
use signal_hook::low_level::pipe;
use std::fmt::{Debug, Formatter};
use std::io;
use std::io::Read;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, RawFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// A reader must never block inside `read` after the poller reported the fd
/// readable, so the descriptor it owns is switched to non-blocking. `O_CLOEXEC`
/// keeps it out of child processes.
pub(crate) fn set_nonblocking_and_cloexec(fd: impl AsFd) -> io::Result<()> {
    let fd = fd.as_fd();
    fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?;
    fcntl_setfd(fd, fcntl_getfd(fd)? | FdFlags::CLOEXEC)?;
    Ok(())
}

/// One read from the tty.
///
/// - `Ok(Some(n))`: `n > 0` bytes read.
/// - `Ok(None)`: would block (nothing to read right now).
/// - `Err(UnexpectedEof)`: the terminal went away. Linux reports a hung-up
///   pty as `EIO`, macOS as a 0-byte read; both are normalised to this.
///
/// `EINTR` is retried internally.
pub(crate) fn read_complete(fd: impl AsFd, buf: &mut [u8]) -> io::Result<Option<usize>> {
    let fd = fd.as_fd();
    loop {
        match read(fd, &mut *buf) {
            Ok(0) | Err(Errno::IO) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => return Ok(Some(n)),
            Err(Errno::INTR) => continue,
            Err(Errno::AGAIN) => return Ok(None),
            Err(e) => return Err(e.into()),
        }
    }
}

#[derive(Deref, DerefMut)]
pub(crate) struct Signals {
    #[deref]
    #[deref_mut]
    inner: Pipe,
    id: SigId,
}

impl Signals {
    pub fn new() -> io::Result<Self> {
        let pipe = Pipe::new().or_else(|_| Err(io::ErrorKind::BrokenPipe))?;

        set_nonblocking_and_cloexec(&pipe.read)?;
        set_nonblocking_and_cloexec(&pipe.write)?;

        let id = unsafe { pipe::register_raw(SIGWINCH, pipe.write.as_fd().try_clone_to_owned()?)? };

        Ok(Self { inner: pipe, id })
    }

    /// Drain the pipe without blocking. True if at least one SIGWINCH was
    /// delivered since the last drain (a burst coalesces into one `true`).
    pub fn drain(&self) -> io::Result<bool> {
        let mut scratch = [0u8; 64];
        let mut had = false;
        loop {
            match read(&self.read, &mut scratch) {
                Ok(0) => break,
                Ok(_) => had = true,
                Err(Errno::AGAIN) => break,
                Err(Errno::INTR) => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(had)
    }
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

impl Drop for Signals {
    fn drop(&mut self) {
        signal_hook::low_level::unregister(self.id);
    }
}
impl Debug for Signals {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Signals").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub struct Waker {
    pub(crate) poller: Arc<Poller>,
    pub(crate) flag: Arc<AtomicBool>,
}

impl Waker {
    pub fn wake(&self) -> io::Result<()> {
        // Flag first, notify second: whichever side the poller is on,
        // it observes the flag after it wakes.
        self.flag.store(true, Ordering::SeqCst);
        self.poller.notify()
    }
}
