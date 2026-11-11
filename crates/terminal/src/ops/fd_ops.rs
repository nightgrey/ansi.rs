//! Termios operations for a terminal file descriptor, and terminal queries.
//!
//! Two traits, one per concern:
//!
//! - [`FdOps`] — the termios side: window size, attributes, raw mode and
//!   non-blocking reads. Blanket-implemented for every [`AsFd`], so any tty
//!   handle (a [`TtyRaw`](crate::TtyRaw), a `File`, a raw fd wrapper) gains the
//!   operations without a wrapper type.
//! - [`TtyOps`] — the interaction side: ask the terminal a question and wait
//!   for the reply. Blanket-implemented for every [`io::Write`], which includes
//!   [`Session`](crate::Session).
//!
//! ```no_run
//! use terminal::ops::fd_ops::{FdOps, TtyOps};
//! use terminal::tty;
//!
//! # fn main() -> std::io::Result<()> {
//! let mut tty = tty();
//!
//! let size = tty.try_size()?;          // columns and rows
//! let cursor = tty.try_cursor_position()?; // blocks for up to 100 ms
//! # let _ = (size, cursor);
//! # Ok(())
//! # }
//! ```
//!
//! Note that [`FdOps`] operates on the descriptor's *current* attributes, so
//! its methods are safe to call from any thread as long as the fd is not used
//! concurrently by another owner.

use ansi::Write as _;
use geometry::{Rect, Size};
use rustix::io::{ioctl_fionbio, FdFlags, fcntl_getfd, fcntl_setfd};
use rustix::termios::{OptionalActions, Termios, Winsize, tcgetattr, tcgetwinsize, tcsetattr};
use std::io;
use std::os::fd::AsFd;
use rustix::fs::{fcntl_getfl, OFlags, fcntl_setfl};


pub type Flags = OFlags;

/// Termios operations on a terminal file descriptor.
///
/// The trait is blanket-implemented for every [`AsFd`], so calling
/// [`try_size`](Self::try_size) or [`with_raw`](Self::with_raw) on a tty handle
/// needs no setup.
///
/// # Example
///
/// ```
/// use std::io;
/// use std::os::fd::AsFd;
/// use terminal::ops::fd_ops::FdOps;
///
/// fn print_size(fd: &impl AsFd) -> io::Result<()> {
///     let size = fd.try_size()?;
///     println!("{}x{}", size.width, size.height);
///     Ok(())
/// }
/// ```
pub trait FdOps {
    /// The terminal window size, in columns and rows.
    ///
    /// Returns whatever the terminal reports, including a zero size for a
    /// pty that has not been sized yet — callers that need a minimum should
    /// clamp rather than assume.
    fn try_size(&self) -> io::Result<Size>;

    /// The terminal window size.
    fn try_rect(&self) -> io::Result<Rect>;

    /// The terminal window size in the original [`Winsize`].
    fn try_winsize(&self) -> io::Result<Winsize>;

    /// Applies `termios` as the terminal's attributes immediately.
    fn set_attributes(&self, termios: &Termios) -> io::Result<()>;

    /// Returns the terminal's current attributes.
    fn get_attributes(&self) -> io::Result<Termios>;

    /// Switches the terminal into raw mode.
    ///
    /// To undo it, capture the attributes first and pass them back to
    /// [`set_attributes`](Self::set_attributes), or use
    /// [`with_raw`](Self::with_raw) when the raw window is scoped.
    fn make_raw(&self) -> io::Result<()>;

    /// Runs `f` with the terminal in raw mode, restoring the previous
    /// attributes afterwards.
    ///
    /// The restore runs even if `f` panics. If both `f` and the restore fail,
    /// `f`'s error is returned — the original failure is the more useful one.
    fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()>;

    /// Enables or disables non-blocking reads and writes on the fd.
    ///
    /// This flag belongs to the *open file description*, not the descriptor,
    /// so it is shared with every `dup` of the same handle.
    fn set_nonblocking(&self, non_blocking: bool) -> io::Result<()>;

    fn get_flags(&self) -> io::Result<OFlags>;
    fn set_flags(&self, flags: Flags) -> io::Result<()>;
}

impl<F: AsFd> FdOps for F {
    fn try_size(&self) -> io::Result<Size> {
        let winsize = self.try_winsize()?;

        Ok(Size::new(winsize.ws_col, winsize.ws_row))
    }
    fn try_rect(&self) -> io::Result<Rect> {
        let winsize = self.try_winsize()?;

        Ok(Rect::new(
            winsize.ws_xpixel,
            winsize.ws_ypixel,
            winsize.ws_col,
            winsize.ws_row,
        ))
    }
    fn try_winsize(&self) -> io::Result<Winsize> {
        Ok(tcgetwinsize(self.as_fd())?)
    }
    fn set_attributes(&self, termios: &Termios) -> io::Result<()> {
        tcsetattr(self, OptionalActions::Now, termios).map_err(Into::into)
    }

    fn get_attributes(&self) -> io::Result<Termios> {
        tcgetattr(self).map_err(Into::into)
    }

    fn make_raw(&self) -> io::Result<()> {
        let mut termios = self.get_attributes()?;
        termios.make_raw();

        self.set_attributes(&termios)
    }

    fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let original = self.get_attributes()?;
        self.make_raw()?;

        // The guard restores the attributes if `f` unwinds; `restore` is the
        // fallible, explicit path taken on the way out.
        let result = f();
        let mut was_restored = false;
        let restore = {
            if was_restored {
                return Ok(());
            }
            was_restored = true;

            tcsetattr(self, OptionalActions::Now, &original).map_err(Into::into)
        };

        result.and(restore)
    }

    fn set_nonblocking(&self, non_blocking: bool) -> io::Result<()> {
        ioctl_fionbio(self, non_blocking).map_err(Into::into)
    }
    fn get_flags(&self) -> io::Result<OFlags> {
        fcntl_getfl(self.as_fd()).map_err(Into::into)
    }
    fn set_flags(&self, flags: Flags) -> io::Result<()> {
        fcntl_setfl(self.as_fd(), flags).map_err(Into::into)
    }
}
