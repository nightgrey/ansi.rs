//! Unbuffered handles to the controlling terminal.
//!
//! Two entry points share the same underlying terminal:
//!
//! - [`tty`] returns a cheap, copyable [`Tty`], mirroring the shape of
//!   [`std::io::Stdin`]/[`std::io::Stdout`] (a global handle plus a lock guard).
//!   Both directions of the terminal go through one bidirectional fd.
//! - [`tty_raw`] returns an owned [`TtyRaw`] that needs no locking.
//!
//! Neither buffers: every `read`/`write` is a single syscall. Both are
//! *unbuffered handles*, not output abstractions — a caller that wants a frame
//! to reach the terminal in one write should take a [`TtyLock`] and hold it for
//! the whole frame.
//!
//! ```no_run
//! use std::io::Write;
//! use terminal::tty;
//!
//! # fn main() -> std::io::Result<()> {
//! let mut tty = tty().lock();
//! // One lock for the whole multi-syscall sequence.
//! tty.write_all(b"\x1b[2J\x1b[H")?;
//! tty.write_all(b"cleared\r\n")?;
//! # Ok(())
//! # }
//! ```

use rustix::termios::isatty;
use std::fmt;
use std::fs::File;
use std::io::{self, BorrowedCursor, IoSlice, IoSliceMut, Read, Write};
use std::ops::Deref;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::sync::{OnceLock, ReentrantLock, ReentrantLockGuard};

/// Returns a cheap, copyable handle to the process's controlling terminal.
///
/// All handles share one global, unbuffered, reentrant [`ReentrantLock`]; see
/// [`Tty::lock`] for exclusive access, or use the [`Read`]/[`Write`] impls on
/// `Tty` for single operations.
pub fn tty() -> Tty {
    static INSTANCE: OnceLock<(ReentrantLock<TtyRaw>, RawFd)> = OnceLock::new();

    let (inner, fd) = INSTANCE.get_or_init(|| {
        let raw = ReentrantLock::new(TtyRaw::new());
        let fd = raw.lock().as_raw_fd();
        (raw, fd)
    });

    Tty { inner, fd }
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

/// A cheap, copyable handle to the process's controlling terminal.
///
/// Constructed by [`tty`]. Reading and writing through the bare handle acquires
/// the lock per call, so take a [`TtyLock`] to keep a multi-write sequence
/// atomic.
#[derive(Clone, Copy)]
pub struct Tty {
    inner: &'static ReentrantLock<TtyRaw>,
    fd: &'static RawFd,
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
    /// The lock is reentrant: taking it again on the same thread succeeds
    /// immediately, which is what lets a write from inside a formatting
    /// callback go through the same handle.
    ///
    /// ```no_run
    /// use std::io::Write;
    /// use terminal::tty;
    ///
    /// # fn main() -> std::io::Result<()> {
    /// let mut t = tty().lock();
    /// write!(t, "\x1b[2J\x1b[H")?;
    /// t.write_all(b"cleared\r\n")?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn lock(&self) -> TtyLock<'static> {
        TtyLock {
            inner: self.inner.lock(),
        }
    }
}

impl fmt::Debug for Tty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tty")
            .field("fd", self.fd)
            .finish_non_exhaustive()
    }
}

/// Generates the [`Read`]/[`Write`] impls for one flavour of shared handle.
///
/// `Tty` and `&Tty` behave identically — the handle is a `Copy` pointer, so
/// "owning" a `&Tty` mutably is just a second way to reach the same lock. One
/// macro body keeps the two impls from drifting.
macro_rules! forward_tty_io {
    ($($ty:ty),+ $(,)?) => {$(
        impl Read for $ty {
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

            // Whole-operation methods: one lock each, so they stay atomic on
            // the bare handle rather than re-locking per chunk.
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

        impl Write for $ty {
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

            // Take the lock once for the whole buffer / whole format, so
            // `write!(tty(), …)` and `tty().write_all(…)` are atomic against
            // other threads.
            fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
                self.lock().write_all(buf)
            }

            fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
                self.lock().write_fmt(args)
            }
        }
    )+};
}

forward_tty_io!(Tty, &Tty);

impl AsFd for Tty {
    fn as_fd(&self) -> BorrowedFd<'_> {
        // SAFETY: the descriptor is owned by the `'static` global, so it stays
        // open for as long as any `Tty` exists.
        unsafe { BorrowedFd::borrow_raw(self.fd.clone()) }
    }
}

impl AsRawFd for Tty {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.fd.clone()
    }
}

impl IntoRawFd for Tty {
    /// Returns a **dup** of the terminal fd — the global keeps the original
    /// open. The caller owns the returned fd and must close it.
    ///
    /// Panics if the process is out of fds (`EMFILE`/`ENFILE`). Prefer
    /// [`AsFd::as_fd`] and dup explicitly when you want fallible behaviour.
    fn into_raw_fd(self) -> RawFd {
        self.fd.clone()
    }
}

/// An exclusive, RAII lock on the shared terminal.
///
/// Returned by [`Tty::lock`]. Derefs to the underlying [`TtyRaw`] and
/// implements [`Read`] and [`Write`]; the lock is released when the guard is
/// dropped.
///
/// ```no_run
/// use std::io::Write;
/// use terminal::tty;
///
/// # fn main() -> std::io::Result<()> {
/// let mut tty = tty().lock();
/// tty.write_all(b"hello")?;
/// tty.flush()?;
/// # Ok(())
/// # }
/// ```
#[repr(transparent)]
pub struct TtyLock<'a> {
    inner: ReentrantLockGuard<'a, TtyRaw>,
}

impl TtyLock<'_> {
    /// Duplicates the locked terminal fd into an owned [`TtyRaw`].
    pub fn try_clone(&self) -> io::Result<TtyRaw> {
        self.inner().try_clone()
    }

    /// A shared borrow of the locked handle.
    ///
    /// Every terminal operation is implemented on `&TtyRaw` as well as on
    /// `&mut TtyRaw`, so the guard only ever needs a shared borrow — which is
    /// what keeps the reentrant lock sound without a `RefCell` and its
    /// double-borrow panics.
    fn inner(&self) -> &TtyRaw {
        &self.inner
    }
}

impl fmt::Debug for TtyLock<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TtyLock")
            .field("fd", &self.inner.as_raw_fd())
            .finish_non_exhaustive()
    }
}

impl Deref for TtyLock<'_> {
    type Target = TtyRaw;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl AsRawFd for TtyLock<'_> {
    fn as_raw_fd(&self) -> RawFd {
        self.inner().as_raw_fd()
    }
}

impl AsFd for TtyLock<'_> {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.inner().as_fd()
    }
}

impl IntoRawFd for TtyLock<'_> {
    /// Returns a **dup** of the locked fd — the guard borrows from a `'static`
    /// so the original is never consumed and stays open. The caller owns the
    /// returned fd and must close it.
    ///
    /// Panics if the process is out of fds (`EMFILE`/`ENFILE`). Prefer
    /// [`AsFd::as_fd`] and dup explicitly when you want fallible behaviour.
    fn into_raw_fd(self) -> RawFd {
        self.inner()
            .try_clone()
            .expect("failed to duplicate the terminal descriptor")
            .into_raw_fd()
    }
}

impl Read for TtyLock<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut raw = self.inner();
        raw.read(buf)
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        let mut raw = self.inner();
        raw.read_vectored(bufs)
    }

    #[inline]
    fn is_read_vectored(&self) -> bool {
        true
    }
}

impl Write for TtyLock<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut raw = self.inner();
        raw.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        let mut raw = self.inner();
        raw.write_vectored(bufs)
    }

    #[inline]
    fn is_write_vectored(&self) -> bool {
        true
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut raw = self.inner();
        raw.flush()
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        let mut raw = self.inner();
        raw.write_all(buf)
    }

    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        let mut raw = self.inner();
        raw.write_all_vectored(bufs)
    }
}

/// An owned handle to the controlling terminal.
///
/// Unlike [`Tty`], a `TtyRaw` is a single fd that is not shared or locked, so
/// it can be used freely from one thread. It is the type the terminal
/// implementations of [`Read`] and [`Write`] operate on directly, and — because
/// every operation goes through [`AsFd`] — both `TtyRaw` and `&TtyRaw`
/// implement them.
#[derive(Debug)]
#[repr(transparent)]
pub struct TtyRaw(OwnedFd);

impl TtyRaw {
    /// Opens a handle to the process's controlling terminal, reusing
    /// [`io::stdout`] when it is a terminal and opening `/dev/tty` otherwise.
    ///
    /// # Errors
    ///
    /// Returns the underlying error if the descriptor cannot be duplicated and
    /// `/dev/tty` cannot be opened.
    pub fn try_new() -> io::Result<Self> {
        Self::try_with(io::stdout())
    }

    /// Opens a handle to the process's controlling terminal.
    ///
    /// # Panics
    ///
    /// Panics if the terminal cannot be opened. Use [`TtyRaw::try_new`] for a
    /// fallible version.
    #[must_use]
    pub fn new() -> Self {
        Self::try_new().expect("failed to open the terminal")
    }

    /// Opens a fresh handle to the controlling terminal (`/dev/tty`).
    ///
    /// Unlike [`try_new`](Self::try_new), which may duplicate an existing
    /// descriptor, this always creates a new open file description. State that
    /// belongs to the description — non-blocking mode above all — can therefore
    /// be changed without affecting any other handle to the same terminal.
    ///
    /// # Errors
    ///
    /// Returns the error from opening `/dev/tty`, which includes the "no
    /// controlling terminal" case.
    pub fn try_open() -> io::Result<Self> {
        Ok(Self(
            File::options()
                .read(true)
                .write(true)
                .open("/dev/tty")?
                .into(),
        ))
    }
    /// Opens a fresh handle to the controlling terminal (`/dev/tty`).
    ///
    /// Returns the result of [`Self::try_new`] in case this fails.
    pub fn try_open_or_new() -> io::Result<Self> {
        Self::try_open().or_else(|e| Self::try_new())
    }

    /// Wraps `fd`, or falls back to opening `/dev/tty` when `fd` is not a
    /// terminal.
    ///
    /// The fallback is what keeps a redirected stdout working: `isatty` is
    /// false, so the terminal is found independently of the redirection.
    ///
    /// # Errors
    ///
    /// Returns the error from duplicating `fd` or from opening `/dev/tty`.
    pub fn try_with(fd: impl AsFd) -> io::Result<Self> {
        Ok(Self(if isatty(&fd) {
            fd.as_fd().try_clone_to_owned()?
        } else {
            File::options()
                .read(true)
                .write(true)
                .open("/dev/tty")?
                .into()
        }))
    }

    pub fn into_inner(self) -> OwnedFd {
        self.0
    }

    /// Duplicates the terminal fd into a new, independent handle.
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self(self.0.try_clone()?))
    }

    /// Duplicates the PTY into an owned FD.
    pub fn try_clone_to_owned(&self) -> io::Result<OwnedFd> {
        self.0.try_clone()
    }
}

impl Default for TtyRaw {
    /// Equivalent to [`TtyRaw::new`].
    ///
    /// # Panics
    ///
    /// Panics if the terminal cannot be opened. Prefer [`TtyRaw::try_new`].
    fn default() -> Self {
        Self::new()
    }
}

impl AsRawFd for TtyRaw {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
}

impl AsFd for TtyRaw {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl FromRawFd for TtyRaw {
    /// # Safety
    ///
    /// `fd` must be an open descriptor this value may take ownership of.
    unsafe fn from_raw_fd(fd: RawFd) -> Self {
        Self(unsafe { FromRawFd::from_raw_fd(fd) })
    }
}

impl IntoRawFd for TtyRaw {
    #[inline]
    fn into_raw_fd(self) -> RawFd {
        self.0.into_raw_fd()
    }
}

/// Generates the [`Read`]/[`Write`] impls for `TtyRaw` and `&TtyRaw`.
///
/// Every operation goes through `as_fd()`, a `&self` borrow, so the `&mut self`
/// the traits demand is vestigial. Implementing both receivers means a
/// `TtyRaw` can be used as a lock-free, shared handle.
macro_rules! forward_raw_io {
    ($($ty:ty),+ $(,)?) => {$(
        impl Read for $ty {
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

        impl Write for $ty {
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

            /// A no-op: writes to a `TtyRaw` are already unbuffered.
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
    )+};
}

forward_raw_io!(TtyRaw, &TtyRaw);
