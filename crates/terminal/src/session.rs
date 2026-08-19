//! Session
//!
//! Sets up and tears down a terminal session, ensuring the terminal is
//! restored to its original state.

use crate::ops::TerminalOps;
use crate::{Latch, Teardown, Tty, TtyRaw, tty};
use ansi::{Kitty, KittyKeyboardProtocol, Mode, ModeSetting, Modes, Write as _};
use derive_more::Deref;
use geometry::Size;
use rustix::termios::Termios;
use smallvec::SmallVec;
use std::io;
use std::io::{Read, Write};
use std::os::fd::*;
use std::sync::atomic::AtomicBool;

static SESSION_LOCKED: AtomicBool = AtomicBool::new(false);

#[derive(Debug)]
pub struct Session {
    tty: TtyRaw,
    teardown: Teardown,
    latch: Latch,
}

impl Session {
    pub fn try_new(options: SessionOptions) -> io::Result<Self> {
        let latch = Latch::try_new(&SESSION_LOCKED)?;
        let mut tty = TtyRaw::try_new()?;
        let original = tty.make_raw()?;
        let modes = SessionPlan::new(options);
        let mut teardown = {
            // The undo owns everything it needs — a dup'd tty, the saved termios,
            // and its own copy of the mode plan — so it can restore from the panic
            // hook with no access to `self`. The only fallible step that must
            // precede arming is this dup; if it fails, raw mode is the sole change
            // applied, so undo exactly that.
            let mut tty = tty.try_clone().inspect_err(|e| {
                let _ = tty.set(&original);
            })?;
            let modes = modes.clone();

            Teardown::new(move || {
                modes
                    .teardown(&mut tty)
                    .and(tty.flush())
                    .and(tty.set(&original))
            })
        };

        // Armed *before* applying, so a mid-`apply` failure is still recoverable
        // (resetting a mode setup never reached is a harmless no-op).
        if let Err(e) = modes.setup(&mut tty).and_then(|_| tty.flush()) {
            let _ = teardown.try_run();
            return Err(e);
        }

        Ok(Session {
            tty,
            teardown,
            latch,
        })
    }

    /// Returns the size of the TTY in columns and rows.
    #[inline]
    pub fn size(&self) -> io::Result<Size> {
        self.tty.size()
    }

    /// Sets TTY attributes.
    #[inline]
    pub fn set(&self, termios: &Termios) -> io::Result<()> {
        self.tty.set(termios)
    }

    #[inline]
    pub fn get(&self) -> io::Result<Termios> {
        self.tty.get()
    }

    /// Makes the TTY raw and returns the previously set attributes.
    ///
    /// You can restore the original attributes with [`TtyRaw::set`].
    #[inline]
    pub fn make_raw(&self) -> io::Result<Termios> {
        self.tty.make_raw()
    }

    /// Runs a function with the terminal in raw mode, restoring the original
    /// attributes on exit.
    #[inline]
    pub fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        self.tty.with_raw(f)
    }

    #[inline]
    pub fn set_non_blocking(&self, non_blocking: bool) -> io::Result<()> {
        self.tty.set_non_blocking(non_blocking)
    }

    /// Tears the session down now instead of at drop. Idempotent.
    pub fn teardown(&mut self) -> io::Result<()> {
        self.teardown.try_run()
    }
}

impl AsFd for Session {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.tty.as_fd()
    }
}
impl AsRawFd for Session {
    fn as_raw_fd(&self) -> RawFd {
        self.tty.as_raw_fd()
    }
}

impl IntoRawFd for Session {
    fn into_raw_fd(self) -> RawFd {
        self.tty.into_raw_fd()
    }
}

impl Write for Session {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.tty.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.tty.flush()
    }
}

impl Read for Session {
    #[inline]
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.tty.read(buf)
    }
}
impl Default for Session {
    fn default() -> Self {
        Self::try_new(SessionOptions::default()).unwrap()
    }
}
/// What [`Session::try_new`] sets up. Defaults to the standard fullscreen
/// TUI session: raw mode, alternate screen, hidden cursor; reporting
/// modes (mouse, focus, bracketed paste) opt in.
#[derive(Debug, Clone, Deref)]
pub struct SessionOptions {
    #[deref]
    modes: Modes,
    kitty: Kitty,
}

impl SessionOptions {
    pub fn set(mut self, mode: Mode) -> Self {
        self.modes.set(mode);
        self
    }

    pub fn reset(mut self, mode: Mode) -> Self {
        self.modes.reset(mode);
        self
    }

    pub fn kitty(mut self, flags: Kitty) -> Self {
        self.kitty = flags;
        self
    }

    #[must_use]
    pub fn alternate_screen(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::AlternateScreen, value);
        self
    }
    #[must_use]
    pub fn text_cursor(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::TextCursor, value);
        self
    }

    #[must_use]
    pub fn mouse_tracking(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::MouseTracking, value);
        self.modes.insert(Mode::ButtonEventMouseTracking, value);
        self.modes.insert(Mode::AnyEventMouseTracking, value);

        self.modes.insert(Mode::SGRMouse, value);
        self
    }

    #[must_use]
    pub fn focus_tracking(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::FocusTracking, value);
        self
    }
    #[must_use]
    pub fn bracketed_paste(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::BracketedPaste, value);
        self
    }
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            modes: Modes::from_iter([
                (Mode::AlternateScreen, ModeSetting::Set),
                (Mode::MouseTracking, ModeSetting::Set),
                (Mode::ButtonEventMouseTracking, ModeSetting::Set),
                (Mode::SGRMouse, ModeSetting::Set),
                (Mode::FocusTracking, ModeSetting::Set),
                (Mode::TextCursor, ModeSetting::Reset),
                (Mode::BracketedPaste, ModeSetting::Reset),
            ]),
            kitty: Kitty::All,
        }
    }
}

/// An ordered plan of mode changes: what setup applies, and — read in reverse
/// with each change negated — what teardown undoes. Ordering is load-bearing
/// (the alternate screen must be the first thing entered and the last thing
/// left), so this is a stack, not a set: deliberately **not** [`ansi::Modes`],
/// whose `HashMap` shape would lose the order.
///
/// Built in one place from [`SessionOptions`]
/// ([`restore_stack`](SessionOptions::restore_stack)) so the option surface and
/// the escape surface can't drift — an option only does something by `push`ing
/// here, and nothing that isn't pushed can be silently "configured but ignored".
#[derive(Debug, Default, Clone)]
struct SessionPlan {
    modes: SmallVec<(Mode, ModeSetting), 32>,
    kitty_keyboard_protocol: Kitty,
}

impl SessionPlan {
    /// The ordered mode plan these options imply — the single source of truth
    /// mapping options to escapes, consumed by [`Session::try_new`]. Every
    /// option with an on-the-wire effect appears here exactly once, so a new
    /// option can't be added to the struct and silently do nothing.
    fn new(options: SessionOptions) -> Self {
        SessionPlan {
            modes: SmallVec::from_iter(options.modes),
            kitty_keyboard_protocol: options.kitty,
        }
    }

    /// Applies every change in order. The caller flushes.
    fn setup(&self, out: &mut impl Write) -> io::Result<()> {
        self.modes
            .iter()
            .try_for_each(|(mode, setting)| Self::write(mode, setting, out))
            .and(out.write_escape(KittyKeyboardProtocol::Push(self.kitty_keyboard_protocol)))
    }

    /// The exact inverse of [`apply`](Self::setup): every change reversed, in
    /// reverse order. Best-effort — keeps going past a write error and returns
    /// the first one, since teardown must attempt every step.
    fn teardown(&self, out: &mut impl Write) -> io::Result<()> {
        self.modes
            .iter()
            .rev()
            .fold(Ok(()), |result, (mode, setting)| {
                result.and_then(|_| Self::write(mode, &setting.reverse(), out))
            })
            .and(out.write_escape(KittyKeyboardProtocol::Pop(
                self.kitty_keyboard_protocol.count(),
            )))
    }

    fn write(mode: &Mode, setting: &ModeSetting, w: &mut impl Write) -> io::Result<()> {
        use ansi::Write;
        match setting {
            ModeSetting::Set => w.write_escape(mode.set()),
            ModeSetting::Reset => w.write_escape(mode.reset()),
            ModeSetting::PermanentlySet => w.write_escape(mode.set()),
            ModeSetting::PermanentlyReset => w.write_escape(mode.reset()),
            _ => Ok(()),
        }
    }
}
