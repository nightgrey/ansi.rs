//! Unbuffered handle to the controlling terminal.
//!
//! Mirrors the shape of `std::io::Stdin`/`Stdout` (a cheap global + a lock
//! guard) but fuses both directions onto a single bidirectional tty fd. No
//! buffering: every `read`/`write` is one syscall.

use std::cell::RefCell;
use std::fmt;
use std::fs::File;
use std::io::{self, BorrowedCursor, BufWriter, IoSlice, IoSliceMut, LineWriter, Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::sync::{Mutex, MutexGuard, OnceLock, ReentrantLock, ReentrantLockGuard};
use derive_more::{Deref};
use rustix::io::ioctl_fionbio;
use rustix::termios::{isatty, tcgetattr, tcgetwinsize, tcsetattr, ControlModes, InputModes, LocalModes, OptionalActions, OutputModes, SpecialCodeIndex, Termios};
use geometry::Size;

type W = BufWriter<TtyRaw>;
type R = TtyRaw;

/// A lockable handle to the process's controlling terminal.
///
/// Cheap to construct; all instances share one global `Mutex<TtyRaw>`, so this
/// behaves like `std::io::stdout()` and `stdin()` fused into one bidirectional
/// handle.
pub fn tty() -> Tty {
    static READ: OnceLock<Mutex<R>> = OnceLock::new();
    static WRITE: OnceLock<ReentrantLock<RefCell<W>>> = OnceLock::new();
    Tty {
        read: READ.get_or_init(|| Mutex::new(TtyRaw::new())),
        write: WRITE.get_or_init(|| ReentrantLock::new(RefCell::new(W::new(TtyRaw::new())))),
    }
}

#[derive(Debug)]
pub struct Tty {
    read: &'static Mutex<R>,
    write: &'static ReentrantLock<RefCell<W>>,
}

impl Tty {
    pub fn new() -> Self {
        tty()
    }
    /// Locks the terminal, returning a guard implementing [`Read`] and
    /// [`Write`].
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use std::io::Write;
    /// use terminal::tty;
    /// let mut t = tty().lock();
    /// // one lock for the whole (multi-syscall) sequence
    /// write!(t, "\x1b[2J\x1b[H")?;
    /// t.write_all(b"cleared\r\n")?;
    /// # Ok::<(), std::io::Error>(())
    /// ```
    pub fn lock(&self) -> TtyLock<'static> {
        TtyLock {
            read: self.read.lock().unwrap_or_else(|e| e.into_inner()),
            write: self.write.lock()
        }
    }

    /// Returns the size of the TTY in columns and rows.
    #[inline]
    pub fn size(&self) -> io::Result<Size> {
       self.lock().size()
    }

    /// Sets TTY attributes.
    #[inline]
    pub fn set(&self, termios: &Termios) -> io::Result<()> {
        self.lock().set(termios)
    }

    #[inline]
    pub fn get(&self) -> io::Result<Termios> {
        self.lock().get()
    }

    /// Makes the TTY raw and returns the previously set attributes.
    ///
    /// You can restore the original attributes with [`TtyRaw::set`].
    #[inline]
    pub fn make_raw(&self) -> io::Result<Termios> {
       self.lock().make_raw()
    }

    /// Runs a function with the terminal in raw mode, restoring the original
    /// attributes on exit.
    #[inline]
    pub fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        self.lock().with_raw(f)
    }

    #[inline]
    pub fn set_non_blocking(&self, non_blocking: bool) -> io::Result<()> {
        self.lock().set_non_blocking(non_blocking)
    }

    /// Returns a cloned, owned [`TtyRaw`].
    pub fn try_clone(&self) -> io::Result<TtyRaw> {
        Ok(self.read.lock().map(|t| t.try_clone()).unwrap_or_else(|_| TtyRaw::try_new())?)
    }
}

impl Read for Tty {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.lock().read(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.lock().read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        true
    }
    // Whole-operation methods: one lock each, so they stay atomic on the bare
    // handle rather than re-locking per chunk.
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.lock().read_to_end(buf)
    }
    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.lock().read_to_string(buf)
    }
    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.lock().read_exact(buf)
    }
    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf(buf)
    }
    fn read_buf_exact(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf_exact(cursor)
    }
}

impl Read for &Tty {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.lock().read(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.lock().read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        true
    }
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.lock().read_to_end(buf)
    }
    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.lock().read_to_string(buf)
    }
    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.lock().read_exact(buf)
    }
    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf(buf)
    }
    fn read_buf_exact(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf_exact(cursor)
    }
}

impl Write for Tty {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.lock().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        true
    }
    fn flush(&mut self) -> io::Result<()> {
        self.lock().flush()
    }
    // Take the lock once for the whole buffer / whole format, so `write!(tty(),
    // …)` and `tty().write_all(…)` are atomic against other threads.
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.lock().write_all(buf)
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        self.lock().write_fmt(args)
    }
}

impl Write for &Tty {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.lock().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        true
    }
    fn flush(&mut self) -> io::Result<()> {
        self.lock().flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.lock().write_all(buf)
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        self.lock().write_fmt(args)
    }
}

impl AsFd for Tty {
    fn as_fd(&self) -> BorrowedFd<'_> {
        unsafe { BorrowedFd::borrow_raw(self.as_raw_fd()) }
    }
}

impl AsRawFd for Tty {
    fn as_raw_fd(&self) -> RawFd {
        self.lock().as_raw_fd()
    }
}

impl IntoRawFd for Tty {
    fn into_raw_fd(self) -> RawFd {
        self.lock().into_raw_fd()
    }
}

#[derive(Debug, Deref)]
pub struct TtyLock<'a> {
    #[deref]
    read: MutexGuard<'a, TtyRaw>,
    write: ReentrantLockGuard<'a, RefCell<W>>,
}

impl AsRawFd for TtyLock<'_> {
    fn as_raw_fd(&self) -> RawFd {
        self.read.as_raw_fd()
    }
}

impl AsFd for TtyLock<'_> {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.read.as_fd()
    }
}

impl IntoRawFd for TtyLock<'_> {
    /// Returns a **dup** of the terminal fd — the guard borrows from a `'static`
    /// so the original is never consumed and stays open. The caller owns the
    /// returned fd and must close it.
    ///
    /// Panics if the process is out of fds (`EMFILE`/`ENFILE`). Prefer
    /// [`AsFd::as_fd`] and dup explicitly when you want fallible behaviour.
    fn into_raw_fd(self) -> RawFd {
        TtyRaw::try_new().expect("failed to open tty").into_raw_fd()
    }
}

impl Read for TtyLock<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.read.read(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.read.read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        true
    }
}


impl Write for TtyLock<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.write.borrow_mut().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.write.borrow_mut().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.write.borrow_mut().is_write_vectored()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.write.borrow_mut().flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.write.borrow_mut().write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.write.borrow_mut().write_all_vectored(bufs)
    }
}

/// A raw, owned handle to the controlling terminal.
#[derive(Debug)]
pub struct TtyRaw(OwnedFd);

impl TtyRaw {
    pub fn try_new() -> io::Result<Self> {
        // Reuse stdout if it's a terminal; otherwise open the controlling
        // terminal directly so we still work when stdout is redirected.
        let stdout = rustix::stdio::stdout();
        Ok(Self(if isatty(stdout) {
            stdout.try_clone_to_owned()?
        } else {
            File::options()
                .read(true)
                .write(true)
                .open("/dev/tty")?
                .into()
        }))
    }

    pub fn new() -> Self {
        Self::try_new().expect("failed to open tty")
    }
    
    pub fn fd() -> RawFd {
        Self::try_new().expect("failed to open tty").into_raw_fd()
    }
    
    /// Returns the size of the TTY in columns and rows.
    #[inline]
    pub fn size(&self) -> io::Result<Size> {
        tcgetwinsize(self.as_fd()).map(|s| Size::new(s.ws_col, s.ws_row)).map_err(Into::into)
    }

    /// Sets TTY attributes.
    #[inline]
    pub fn set(&self, termios: &Termios) -> io::Result<()> {
        tcsetattr(&self, OptionalActions::Now, termios).map_err(Into::into)
    }

    #[inline]
    pub fn get(&self) -> io::Result<Termios> {
        tcgetattr(&self).map_err(Into::into)
    }

    /// Makes the TTY raw and returns the previously set attributes.
    ///
    /// You can restore the original attributes with [`TtyRaw::set`].
    #[inline]
    pub fn make_raw(&self) -> io::Result<Termios> {
        // `tcgetattr` is ENOTTY on a non-terminal, but `TtyRaw` guarantees a
        // real tty (it opens /dev/tty when stdout isn't one), so this holds.
        let termios = self.get()?;

        let mut raw = termios.clone();
        raw.make_raw();
        self.set(&raw)?;

        Ok(termios)
    }

    /// Runs a function with the terminal in raw mode, restoring the original
    /// attributes on exit.
    #[inline]
    pub fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let original = self.make_raw()?;
        let result = f();
        self.set(&original)?;
        result
    }

    #[inline]
    pub fn set_non_blocking(&self, non_blocking: bool) -> io::Result<()> {
        ioctl_fionbio(&self, non_blocking).map_err(Into::into)
    }

    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self(self.0.try_clone()?))
    }

    pub fn into_inner(self) -> OwnedFd {
        self.0
    }

    pub fn as_inner(&self) -> &OwnedFd {
        &self.0
    }

}

impl AsRawFd for TtyRaw {
    fn as_raw_fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
}

impl AsFd for TtyRaw {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl FromRawFd for TtyRaw {
    unsafe fn from_raw_fd(fd: RawFd) -> Self {
        Self(FromRawFd::from_raw_fd(fd))
    }
}

impl IntoRawFd for TtyRaw {
    fn into_raw_fd(self) -> RawFd {
        self.0.into_raw_fd()
    }
}

// All ops go through `as_fd()` (a `&self` borrow), so the `&mut self` the traits
// demand is vestigial — implement on `&TtyRaw` too and `tty_raw()` becomes a
// lock-free concurrent handle.
impl Read for TtyRaw {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        rustix::io::read(self.as_fd(), buf).map_err(Into::into)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        rustix::io::readv(self.as_fd(), bufs).map_err(Into::into)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        true
    }

}

impl Read for &TtyRaw {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        rustix::io::read(self.as_fd(), buf).map_err(Into::into)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        rustix::io::readv(self.as_fd(), bufs).map_err(Into::into)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        true
    }
}

impl Write for TtyRaw {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        rustix::io::write(self.as_fd(), buf).map_err(Into::into)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        rustix::io::writev(self.as_fd(), bufs).map_err(Into::into)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        true
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Write for &TtyRaw {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        rustix::io::write(self.as_fd(), buf).map_err(Into::into)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        rustix::io::writev(self.as_fd(), bufs).map_err(Into::into)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        true
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}