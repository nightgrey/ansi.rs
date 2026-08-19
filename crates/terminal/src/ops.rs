use geometry::Size;
use rustix::io::ioctl_fionbio;
use rustix::stdio::stdout;
use rustix::termios::{OptionalActions, Termios, tcgetattr, tcgetwinsize, tcsetattr};
use std::io;
use std::os::fd::AsFd;

pub trait TerminalOps {
    fn size(&self) -> io::Result<Size>;
    fn set(&self, termios: &Termios) -> io::Result<()>;
    fn get(&self) -> io::Result<Termios>;
    fn make_raw(&self) -> io::Result<Termios>;
    fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()>;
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
    /// Runs a function with the terminal in raw mode, restoring the original
    /// attributes on exit.
    #[inline]
    fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let original = self.make_raw()?;
        let result = f();
        self.set(&original)?;
        result
    }
    fn make_raw(&self) -> io::Result<Termios> {
        let termios = self.get()?;
        let mut raw = termios.clone();
        raw.make_raw();
        self.set(&raw)?;
        Ok(termios)
    }
    fn set_non_blocking(&self, non_blocking: bool) -> io::Result<()> {
        ioctl_fionbio(self, non_blocking).map_err(Into::into)
    }
}
