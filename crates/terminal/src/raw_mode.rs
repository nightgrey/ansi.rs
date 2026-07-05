use parking_lot::Mutex;
use rustix::termios::{OptionalActions, Termios, tcgetattr, tcsetattr};
use utils::slot;

use std::io;
use std::os::fd::AsFd;

slot!(pub RawModeSlot, Termios);

/// RAII guard that saves the original termios and restores it on drop.
///
/// This is the foundation for panic-safe terminal cleanup: even if the
/// application panics, the Drop impl runs (unless `panic = "abort"`) and
/// the terminal returns to its original state.
///
/// The guard opens `/dev/tty` to get an owned fd that is valid for the
/// lifetime of the guard, avoiding unsafe `BorrowedFd` construction.
pub struct RawModeGuard {
    original: Termios,
    file: std::fs::File,
}

impl RawModeGuard {
    /// Enter raw mode on the controlling terminal, returning a guard that
    /// restores the original termios on drop.
    pub fn new() -> io::Result<Self> {
        Self::with(std::fs::File::open("/dev/tty")?)
    }

    /// Enter raw mode on a specific terminal file (e.g., a PTY slave for testing).
    pub fn with(file: std::fs::File) -> io::Result<Self> {
        let original = enable_raw(&file)?;
        RawModeSlot::set(original.clone());

        Ok(Self { original, file })
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        // Best-effort restore — ignore errors during cleanup.
        let _ = disable_raw(&self.file, &self.original);
        RawModeSlot::clear();
    }
}

pub fn enable_raw(fd: impl AsFd) -> io::Result<Termios> {
    let original = tcgetattr(&fd)?;
    let mut raw = original.clone();
    raw.make_raw();
    tcsetattr(&fd, OptionalActions::Now, &raw)?;
    Ok(original)
}

pub fn disable_raw(fd: impl AsFd, termios: &Termios) -> io::Result<()> {
    tcsetattr(&fd, OptionalActions::Now, termios).map_err(|e| e.into())
}