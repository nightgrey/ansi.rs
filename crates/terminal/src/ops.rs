//! Termios operations for a terminal file descriptor.
//!
//! [`TerminalOps`] is implemented for every [`AsFd`] type, so any tty handle
//! (a [`TtyRaw`](crate::TtyRaw), a `File`, a raw fd wrapper) gains size
//! queries, raw-mode toggling and non-blocking control without a wrapper type.

use geometry::Size;
use rustix::io::ioctl_fionbio;
use rustix::termios::{OptionalActions, Termios, tcgetattr, tcgetwinsize, tcsetattr};
use std::io;
use std::os::fd::AsFd;

/// Terminal control operations, available on any terminal file descriptor.
///
/// The trait is blanket-implemented for every `AsFd`, so calling
/// [`size`](Self::size) or [`with_raw`](Self::with_raw) on a tty handle needs
/// no setup. All methods operate on the descriptor's current attributes and
/// are safe to call from any thread as long as the fd is not used concurrently.
pub trait TerminalOps {
    /// The terminal window size in columns and rows.
    fn size(&self) -> io::Result<Size>;

    /// Applies `termios` as the terminal's attributes immediately.
    fn set(&self, termios: &Termios) -> io::Result<()>;

    /// Returns the terminal's current attributes.
    fn get(&self) -> io::Result<Termios>;

    /// Switches the terminal into raw mode, returning the attributes that were
    /// in effect beforehand.
    ///
    /// The returned [`Termios`] can be passed back to [`set`](Self::set) to
    /// restore the original state. Prefer [`with_raw`](Self::with_raw) when the
    /// raw window is scoped.
    fn make_raw(&self) -> io::Result<Termios>;

    /// Runs `f` with the terminal in raw mode, restoring the previous
    /// attributes afterwards, even if `f` returns an error.
    fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()>;

    /// Enables or disables non-blocking reads and writes on the fd.
    fn set_non_blocking(&self, non_blocking: bool) -> io::Result<()>;
}

impl<F: AsFd> TerminalOps for F {
    fn size(&self) -> io::Result<Size> {
        tcgetwinsize(self.as_fd())
            .map(|s| Size::new(s.ws_col, s.ws_row))
            .map_err(Into::into)
    }

    fn set(&self, termios: &Termios) -> io::Result<()> {
        tcsetattr(self, OptionalActions::Now, termios).map_err(Into::into)
    }

    fn get(&self) -> io::Result<Termios> {
        tcgetattr(self).map_err(Into::into)
    }

    fn make_raw(&self) -> io::Result<Termios> {
        let termios = self.get()?;
        let mut raw = termios.clone();
        raw.make_raw();
        self.set(&raw)?;
        Ok(termios)
    }

    fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let original = self.make_raw()?;
        let result = f();
        self.set(&original)?;
        result
    }

    fn set_non_blocking(&self, non_blocking: bool) -> io::Result<()> {
        ioctl_fionbio(self, non_blocking).map_err(Into::into)
    }
}
