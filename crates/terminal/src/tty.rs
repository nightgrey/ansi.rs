//! Unbuffered handles to the controlling terminal.
//!
//! Two entry points share the same underlying fd:
//!
//! - [`tty`] returns a cheap, lockable [`Tty`], mirroring the shape of
//!   [`std::io::Stdin`]/[`std::io::Stdout`] (a global handle plus a lock guard).
//!   Both directions of the terminal go through one bidirectional fd.
//! - [`tty_raw`] returns an owned [`TtyRaw`] that needs no locking.
//!
//! Neither buffers: every `read`/`write` is a single syscall.

use rustix::termios::isatty;
use std::cell::RefCell;
use std::fmt;
use std::fs::File;
use std::io::{self, BorrowedCursor, IoSlice, IoSliceMut, Read, Write};
use std::ops::Deref;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::sync::{OnceLock, ReentrantLock, ReentrantLockGuard};

/// A cheap, copyable handle to the process's controlling terminal.
///
/// All instances share one global, unbuffered, reentrant
/// `ReentrantLock<RefCell<TtyRaw>>`; see [`lock`](Tty::lock) for exclusive
/// access, or use the [`Read`]/[`Write`] impls on `Tty` for single operations.
pub fn tty() -> Tty {
    static TTY: OnceLock<ReentrantLock<RefCell<TtyRaw>>> = OnceLock::new();

    Tty {
        inner: TTY.get_or_init(|| ReentrantLock::new(RefCell::new(TtyRaw::new()))),
    }
}

/// Opens a new, owned handle to the controlling terminal.
///
/// Unlike [`tty`], the returned [`TtyRaw`] is not shared or locked, so it can
/// be used from one thread without contention. It occupies an extra fd; drop it
/// to release that fd.
///
/// # Panics
///
/// Panics if the terminal cannot be opened. Use [`TtyRaw::try_new`] for a
/// fallible version.
pub fn tty_raw() -> TtyRaw {
    TtyRaw::new()
}

/// A lockable handle to the process's controlling terminal.
///
/// Constructed by [`tty`]; cheap to copy. Reading and writing through the
/// bare handle acquires the lock per call, so take a [`TtyLock`] to keep a
/// multi-write sequence atomic.
#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct Tty {
    inner: &'static ReentrantLock<RefCell<TtyRaw>>,
}

impl Default for Tty {
    fn default() -> Self {
        Self::new()
    }
}

impl Tty {
    /// Returns the process-wide terminal handle; equivalent to [`tty`].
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
            inner: self.inner.lock(),
        }
    }

    /// Duplicates the underlying fd into a new, owned [`TtyRaw`].
    ///
    /// The returned handle is independent of the shared terminal and borrows
    /// nothing from it; the caller owns and eventually closes the new fd.
    pub fn try_clone(&self) -> io::Result<TtyRaw> {
        self.lock().try_clone()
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

/// An exclusive, RAII lock on the shared terminal.
///
/// Returned by [`Tty::lock`]. Derefs to the underlying [`TtyRaw`] and
/// implements [`Read`] and [`Write`]; the lock is released when the guard is
/// dropped.
#[derive(Debug)]
#[repr(transparent)]
pub struct TtyLock<'a> {
    inner: ReentrantLockGuard<'a, RefCell<TtyRaw>>,
}

impl TtyLock<'_> {
    /// Duplicates the locked terminal fd into an owned [`TtyRaw`].
    pub fn try_clone(&self) -> io::Result<TtyRaw> {
        self.borrow().try_clone()
    }
}
impl<'a> Deref for TtyLock<'a> {
    type Target = RefCell<TtyRaw>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl AsRawFd for TtyLock<'_> {
    fn as_raw_fd(&self) -> RawFd {
        self.deref().borrow().as_raw_fd()
    }
}

impl AsFd for TtyLock<'_> {
    fn as_fd(&self) -> BorrowedFd<'_> {
        unsafe { BorrowedFd::borrow_raw(self.as_raw_fd()) }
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
        self.inner.borrow_mut().read(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.inner.borrow_mut().read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        true
    }
}

impl Write for TtyLock<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.borrow_mut().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.inner.borrow_mut().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.inner.borrow_mut().is_write_vectored()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.borrow_mut().flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.inner.borrow_mut().write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.inner.borrow_mut().write_all_vectored(bufs)
    }
}

/// An owned handle to the controlling terminal.
///
/// Unlike [`Tty`], a `TtyRaw` is a single fd that is not shared or locked, so
/// it can be used freely from one thread. It is the type the terminal
/// implementations of [`Read`] and [`Write`] operate on directly.
#[derive(Debug)]
#[repr(transparent)]
pub struct TtyRaw(OwnedFd);

impl Default for TtyRaw {
    fn default() -> Self {
        Self::new()
    }
}

impl TtyRaw {
    /// Opens the controlling terminal, falling back to `/dev/tty` when stdout
    /// is not a terminal (for example when output is redirected).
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

    /// Opens the controlling terminal.
    ///
    /// # Panics
    ///
    /// Panics if the terminal cannot be opened. Use [`try_new`](Self::try_new)
    /// for a fallible version.
    pub fn new() -> Self {
        Self::try_new().expect("failed to open tty")
    }

    /// Duplicates the terminal fd into a new, independent handle.
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self(self.0.try_clone()?))
    }

    /// Consumes the handle, returning the underlying [`OwnedFd`].
    pub fn into_inner(self) -> OwnedFd {
        self.0
    }

    /// Borrows the underlying [`OwnedFd`].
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
