//! Terminal session lifecycle.
//!
//! A [`Session`] is an exclusive claim on the controlling terminal while it is
//! alive. [`Session::try_new`] switches the terminal into the modes described
//! by its [`SessionOptions`] and records how to undo them; the terminal is
//! restored on drop, on an explicit [`Session::teardown`], or from the panic
//! hook. Only one session can exist at a time, enforced by a process-wide
//! [`Latch`].

use crate::ops::TerminalOps;
use crate::{Latch, Teardown, TtyRaw};
use ansi::{Kitty, KittyKeyboardProtocol, Mode, ModeSetting, Modes, Write as _};
use derive_more::Deref;
use geometry::Size;
use rustix::termios::Termios;
use smallvec::SmallVec;
use std::io;
use std::io::{Read, Write};
use std::os::fd::*;
use std::sync::atomic::AtomicBool;

/// Guards the single-session-per-process invariant by holding the only [`Latch`].
static SESSION_LOCKED: AtomicBool = AtomicBool::new(false);

/// An exclusive, restorable terminal session.
///
/// Constructing a session applies raw mode and the [`SessionOptions`] mode set,
/// and arms a teardown that restores the terminal. The session holds an owned
/// handle to the tty and is the natural [`Read`]/[`Write`] target for its
/// lifetime.
#[derive(Debug)]
pub struct Session {
    tty: TtyRaw,
    teardown: Teardown,
    latch: Latch,
}

impl Session {
    /// Opens an exclusive session with the given `options`, or fails if another
    /// session is already live or the terminal cannot be put into the requested
    /// state.
    ///
    /// On success the terminal is in raw mode with the option modes applied;
    /// they are undone on drop. On failure the terminal is left exactly as it
    /// was found: any partial setup is rolled back before returning the error.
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

    /// Returns the terminal size in columns and rows.
    #[inline]
    pub fn size(&self) -> io::Result<Size> {
        self.tty.size()
    }

    /// Applies `termios` as the terminal's attributes immediately.
    #[inline]
    pub fn set(&self, termios: &Termios) -> io::Result<()> {
        self.tty.set(termios)
    }

    /// Returns the terminal's current attributes.
    #[inline]
    pub fn get(&self) -> io::Result<Termios> {
        self.tty.get()
    }

    /// Switches the terminal into raw mode, returning the attributes that were
    /// in effect beforehand.
    ///
    /// Pass the result back to [`set`](Self::set) to restore them, or use
    /// [`with_raw`](Self::with_raw) for a scoped window.
    #[inline]
    pub fn make_raw(&self) -> io::Result<Termios> {
        self.tty.make_raw()
    }

    /// Runs `f` with the terminal in raw mode, restoring the previous
    /// attributes afterwards even if `f` returns an error.
    #[inline]
    pub fn with_raw(&self, f: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        self.tty.with_raw(f)
    }

    /// Enables or disables non-blocking reads and writes on the session's tty.
    #[inline]
    pub fn set_non_blocking(&self, non_blocking: bool) -> io::Result<()> {
        self.tty.set_non_blocking(non_blocking)
    }

    /// Restores the terminal now instead of at drop.
    ///
    /// Idempotent: a later drop, or the panic hook, becomes a no-op.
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
/// The terminal state a [`Session`] is built with.
///
/// The default describes a standard fullscreen TUI: the alternate screen is
/// entered, the cursor is hidden, and mouse and focus reporting are enabled.
/// Builder methods adjust individual modes; only modes named here are touched,
/// so anything omitted keeps whatever state the terminal already had.
///
/// The type derefs to [`ansi::Modes`], so [`Modes`] methods are available
/// directly as well.
#[derive(Debug, Clone, Deref)]
pub struct SessionOptions {
    #[deref]
    modes: Modes,
    kitty: Kitty,
}

impl SessionOptions {
    /// Turns `mode` on for the duration of the session.
    pub fn set_mode(mut self, mode: Mode) -> Self {
        self.modes.set(mode);
        self
    }

    /// Turns `mode` off for the duration of the session.
    pub fn reset_mode(mut self, mode: Mode) -> Self {
        self.modes.reset(mode);
        self
    }

    /// Sets the Kitty keyboard protocol flags to push while the session is live.
    pub fn kitty_keyboard(mut self, flags: Kitty) -> Self {
        self.kitty = flags;
        self
    }

    /// Selects whether the alternate screen is entered (default: set).
    #[must_use]
    pub fn alternate_screen(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::AlternateScreen, value);
        self
    }

    /// Selects whether the text cursor is shown (default: reset, i.e. hidden).
    #[must_use]
    pub fn text_cursor(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::TextCursor, value);
        self
    }

    /// Enables or disables all mouse-tracking modes, including SGR reporting.
    #[must_use]
    pub fn mouse_tracking(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::MouseTracking, value);
        self.modes.insert(Mode::ButtonEventMouseTracking, value);
        self.modes.insert(Mode::AnyEventMouseTracking, value);

        self.modes.insert(Mode::SGRMouse, value);
        self
    }

    /// Enables or disables focus in/out event reporting.
    #[must_use]
    pub fn focus_tracking(mut self, value: ModeSetting) -> Self {
        self.modes.insert(Mode::FocusTracking, value);
        self
    }

    /// Enables or disables bracketed paste reporting.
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

/// An ordered plan of mode changes, derived once from [`SessionOptions`].
///
/// [`setup`](Self::setup) applies the changes in order and
/// [`teardown`](Self::teardown) is its exact inverse: the same changes in
/// reverse order, each negated. Ordering matters (the alternate screen must be
/// entered first and left last), so this is a stack rather than a set. It is
/// deliberately not [`ansi::Modes`], whose `HashMap` shape would lose the order.
#[derive(Debug, Default, Clone)]
struct SessionPlan {
    modes: SmallVec<(Mode, ModeSetting), 32>,
    kitty_keyboard_protocol: Kitty,
}

impl SessionPlan {
    /// Captures the ordered mode plan implied by `options`.
    ///
    /// This is the single place where option fields become escape sequences, so
    /// every option with an on-the-wire effect appears here exactly once and a
    /// field cannot be configured without being applied.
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

    /// The exact inverse of [`setup`](Self::setup): every change reversed, in
    /// reverse order.
    ///
    /// Best-effort: keeps going past a write error and returns the first one,
    /// since teardown must attempt every step.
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

    /// Writes one mode change, treating permanently-set/reset like set/reset.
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
