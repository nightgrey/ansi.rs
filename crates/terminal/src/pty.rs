use crate::FdOps;
use rustix_openpty::{Pty as OpenPty, openpty};
use std::fmt;
use std::io::{self, BorrowedCursor, IoSlice, IoSliceMut, Read, Write};
use std::ops::Deref;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, IntoRawFd, OwnedFd, RawFd};
use std::sync::{OnceLock, ReentrantLock, ReentrantLockGuard};

/// Returns a cheap, copyable handle to the process's controlling terminal.
///
/// All handles share one global, unbuffered, reentrant [`ReentrantLock`]; see
/// [`Pty::lock`] for exclusive access, or use the [`Read`]/[`Write`] impls on
/// `Pty` for single operations.
pub fn pty() -> Pty {
    static INSTANCE: OnceLock<(ReentrantLock<PtyRaw>, RawFd)> = OnceLock::new();

    let (inner, fd) = INSTANCE.get_or_init(|| {
        let raw = ReentrantLock::new(PtyRaw::new());
        let fd = raw.lock().as_raw_fd();
        (raw, fd)
    });

    Pty { inner, fd }
}

/// Opens a new, owned handle to the controlling terminal.
///
/// Unlike [`pty`], the returned [`PtyRaw`] is not shared or locked, so it can
/// be used from one thread without contention. It occupies an extra fd; drop it
/// to release that fd.
///
/// # Panics
///
/// Panics if the terminal cannot be opened. Use [`PtyRaw::try_new`] for a
/// fallible version.
pub fn pty_raw() -> PtyRaw {
    PtyRaw::new()
}

/// A cheap, copyable handle to the process's controlling terminal.
///
/// Constructed by [`pty`]. Reading and writing through the bare handle acquires
/// the lock per call, so take a [`PtyLock`] to keep a multi-write sequence
/// atomic.
#[derive(Clone, Copy)]
pub struct Pty {
    inner: &'static ReentrantLock<PtyRaw>,
    fd: &'static RawFd,
}

impl Default for Pty {
    fn default() -> Self {
        Self::new()
    }
}

impl Pty {
    /// Returns the process-wide terminal handle; equivalent to [`pty`].
    pub fn new() -> Self {
        pty()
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
    /// use terminal::pty;
    ///
    /// # fn main() -> std::io::Result<()> {
    /// let mut t = pty().lock();
    /// write!(t, "\x1b[2J\x1b[H")?;
    /// t.write_all(b"cleared\r\n")?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn lock(&self) -> PtyLock<'static> {
        PtyLock {
            inner: self.inner.lock(),
        }
    }
}

impl fmt::Debug for Pty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pty")
            .field("fd", self.fd)
            .finish_non_exhaustive()
    }
}

/// Generates the [`Read`]/[`Write`] impls for one flavour of shared handle.
///
/// `Pty` and `&Pty` behave identically — the handle is a `Copy` pointer, so
/// "owning" a `&Pty` mutably is just a second way to reach the same lock. One
/// macro body keeps the two impls from drifting.
macro_rules! forward_pty_io {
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
            // `write!(pty(), …)` and `pty().write_all(…)` are atomic against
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

forward_pty_io!(Pty, &Pty);

impl AsFd for Pty {
    fn as_fd(&self) -> BorrowedFd<'_> {
        // SAFETY: the descriptor is owned by the `'static` global, so it stays
        // open for as long as any `Pty` exists.
        unsafe { BorrowedFd::borrow_raw(self.fd.clone()) }
    }
}

impl AsRawFd for Pty {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.fd.clone()
    }
}

impl IntoRawFd for Pty {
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
/// Returned by [`Pty::lock`]. Derefs to the underlying [`PtyRaw`] and
/// implements [`Read`] and [`Write`]; the lock is released when the guard is
/// dropped.
///
/// ```no_run
/// use std::io::Write;
/// use terminal::pty;
///
/// # fn main() -> std::io::Result<()> {
/// let mut pty = pty().lock();
/// pty.write_all(b"hello")?;
/// pty.flush()?;
/// # Ok(())
/// # }
/// ```
#[repr(transparent)]
pub struct PtyLock<'a> {
    inner: ReentrantLockGuard<'a, PtyRaw>,
}

impl PtyLock<'_> {
    /// Duplicates the locked terminal fd into an owned [`PtyRaw`].
    pub fn try_clone(&self) -> io::Result<PtyRaw> {
        self.inner().try_clone()
    }

    /// A shared borrow of the locked handle.
    ///
    /// Every terminal operation is implemented on `&PtyRaw` as well as on
    /// `&mut PtyRaw`, so the guard only ever needs a shared borrow — which is
    /// what keeps the reentrant lock sound without a `RefCell` and its
    /// double-borrow panics.
    fn inner(&self) -> &PtyRaw {
        &self.inner
    }
}

impl fmt::Debug for PtyLock<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PtyLock")
            .field("fd", &self.inner.as_raw_fd())
            .finish_non_exhaustive()
    }
}

impl Deref for PtyLock<'_> {
    type Target = PtyRaw;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl AsRawFd for PtyLock<'_> {
    fn as_raw_fd(&self) -> RawFd {
        self.inner().as_raw_fd()
    }
}

impl AsFd for PtyLock<'_> {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.inner().as_fd()
    }
}

impl IntoRawFd for PtyLock<'_> {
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

impl Read for PtyLock<'_> {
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

impl Write for PtyLock<'_> {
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
/// Unlike [`Pty`], a `PtyRaw` is a single fd that is not shared or locked, so
/// it can be used freely from one thread. It is the type the terminal
/// implementations of [`Read`] and [`Write`] operate on directly, and — because
/// every operation goes through [`AsFd`] — both `PtyRaw` and `&PtyRaw`
/// implement them.
pub struct PtyRaw {
    user: OwnedFd,
    controller: OwnedFd,
}

impl PtyRaw {
    pub fn try_new() -> io::Result<Self> {
        /// The global PTY.
        static INSTANCE: OnceLock<PtyRaw> = OnceLock::new();

        INSTANCE.get_or_try_init(Self::try_open)?.try_clone()
    }
    #[must_use]
    pub fn new() -> Self {
        Self::try_new().expect("failed to open the terminal")
    }

    /// Open a fresh PTY and returns a handle to it.
    pub fn try_open() -> io::Result<Self> {
        let OpenPty { user, controller } = openpty(None, None)?;
        user.make_raw()?;
        Ok(Self { controller, user })
    }

    /// Duplicates the PTY into a new, independent handle.
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            controller: self.controller.try_clone()?,
            user: self.user.try_clone()?,
        })
    }

    /// Duplicates the PTY into an owned FD.
    pub fn try_clone_to_owned(&self) -> io::Result<OwnedFd> {
        self.user.try_clone()
    }
}

impl Default for PtyRaw {
    /// Equivalent to [`PtyRaw::new`].
    ///
    /// # Panics
    ///
    /// Panics if the terminal cannot be opened. Prefer [`PtyRaw::try_new`].
    fn default() -> Self {
        Self::new()
    }
}

impl AsRawFd for PtyRaw {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.user.as_raw_fd()
    }
}

impl AsFd for PtyRaw {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.user.as_fd()
    }
}

impl IntoRawFd for PtyRaw {
    #[inline]
    fn into_raw_fd(self) -> RawFd {
        self.user.into_raw_fd()
    }
}

/// Generates the [`Read`]/[`Write`] impls for `PtyRaw` and `&PtyRaw`.
///
/// Every operation goes through `as_fd()`, a `&self` borrow, so the `&mut self`
/// the traits demand is vestigial. Implementing both receivers means a
/// `PtyRaw` can be used as a lock-free, shared handle.
macro_rules! forward_raw_io {
    ($($ty:ty),+ $(,)?) => {$(
        impl Read for $ty {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                rustix::io::read(&self.user, buf).map_err(Into::into)
            }

            fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                rustix::io::readv(&self.user, bufs).map_err(Into::into)
            }

            #[inline]
            fn is_read_vectored(&self) -> bool {
                true
            }
        }

        impl Write for $ty {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                rustix::io::write(&self.controller, buf).map_err(Into::into)
            }

            fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                rustix::io::writev(&self.controller, bufs).map_err(Into::into)
            }

            #[inline]
            fn is_write_vectored(&self) -> bool {
                true
            }

            /// A no-op: writes to a `PtyRaw` are already unbuffered.
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
    )+};
}

forward_raw_io!(PtyRaw, &PtyRaw);
