//! Session
//!
//! Sets up and tears down a terminal session, ensuring the terminal is
//! restored to its original state.

use std::io;
use std::io::{Read, Write};
use std::os::fd::*;
use std::sync::atomic::AtomicBool;
use derive_more::{Deref, DerefMut};
use rustix::io::ioctl_fionbio;
use rustix::termios::{tcgetattr, tcgetwinsize, tcsetattr, ControlModes, InputModes, LocalModes, OptionalActions, OutputModes, Termios};
use smallvec::SmallVec;
use ansi::{Mode};
use geometry::Size;
use crate::{tty, Latch, Teardown, TtyLock, TtyRaw};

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
        let modes = ModeChanges::new(options);
        let mut teardown = {
            // The undo owns everything it needs — a dup'd tty, the saved termios,
            // and its own copy of the mode plan — so it can restore from the panic
            // hook with no access to `self`. The only fallible step that must
            // precede arming is this dup; if it fails, raw mode is the sole change
            // applied, so undo exactly that.
            let mut tty = tty.try_clone().map_err(|e| {
                let _ = tty.set(&original);
                e
            })?;
            let modes = modes.clone();

            Teardown::new(move || {
                modes.teardown(&mut tty).and(tty.flush()).and(tty.set(&original))
            })
        };

        // Armed *before* applying, so a mid-`apply` failure is still recoverable
        // (resetting a mode setup never reached is a harmless no-op).
        if let Err(e) = modes.apply(&mut tty).and_then(|_| tty.flush()) {
            let _ = teardown.try_run();
            return Err(e);
        }

        Ok(Session { tty, teardown, latch })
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
/// What [`Session::try_new`] sets up. Defaults to the standard fullscreen
/// TUI session: raw mode, alternate screen, hidden cursor; reporting
/// modes (mouse, focus, bracketed paste) opt in.
#[derive(Debug, Clone)]
pub struct SessionOptions {
    /// Enable alternate screen buffer (`CSI ? 1049 h`).
    ///
    /// When enabled, the terminal switches to a separate screen buffer,
    /// preserving the original scrollback. On exit, the original screen
    /// is restored.
    ///
    /// Use this for full-screen applications. For inline mode (preserving
    /// scrollback), leave this `false`.
    pub alternate_screen: bool,

    /// Enable mouse capture with SGR encoding, resetting legacy/alternate
    /// mouse encodings first and then applying `CSI ? 1000;1002;1006 h`
    /// (plus split-form compatibility).
    ///
    /// Enables:
    /// - Normal mouse tracking (1000)
    /// - Button event tracking (1002)
    /// - SGR extended coordinates (1006) - supports coordinates > 223
    pub mouse_tracking: bool,

    /// Enable bracketed paste mode (`CSI ? 2004 h`).
    ///
    /// When enabled, pasted text is wrapped in escape sequences:
    /// - Start: `ESC [ 200 ~`
    /// - End: `ESC [ 201 ~`
    ///
    /// This allows distinguishing pasted text from typed text.
    pub bracketed_paste: bool,

    /// Enable focus change events (`CSI ? 1004 h`).
    ///
    /// When enabled, the terminal sends events when focus is gained or lost:
    /// - Focus in: `ESC [ I`
    /// - Focus out: `ESC [ O`
    pub focus_tracking: bool,

    /// Enable text cursor visibility (`CSI ? 25 h`).
    pub text_cursor: bool,
}

impl SessionOptions {
    #[must_use]
    pub fn alternate_screen(mut self, value: bool) -> Self {
        self.alternate_screen = value;
        self
    }
    #[must_use]
    pub fn text_cursor(mut self, value: bool) -> Self {
        self.text_cursor = value;
        self
    }
    #[must_use]
    pub fn mouse_tracking(mut self, value: bool) -> Self {
        self.mouse_tracking = value;
        self
    }
    #[must_use]
    pub fn focus_tracking(mut self, value: bool) -> Self {
        self.focus_tracking = value;
        self
    }
    #[must_use]
    pub fn bracketed_paste(mut self, value: bool) -> Self {
        self.bracketed_paste = value;
        self
    }
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            alternate_screen: true,
            text_cursor: false,
            mouse_tracking: false,
            focus_tracking: false,
            bracketed_paste: false,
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
#[derive(Debug, Default, Clone, Deref, DerefMut)]
struct ModeChanges(SmallVec<(Mode, bool), 32>);

impl ModeChanges {
    /// The ordered mode plan these options imply — the single source of truth
    /// mapping options to escapes, consumed by [`Session::try_new`]. Every
    /// option with an on-the-wire effect appears here exactly once, so a new
    /// option can't be added to the struct and silently do nothing.
    fn new(session_options: SessionOptions) -> Self {
        let mut stack = ModeChanges::default();
        stack.push_if(
            session_options.alternate_screen,
            Mode::AlternateScreenSaveCursor,
            true,
        );
        // The terminal starts with the cursor *visible*, so hiding it is the
        // deviation that needs an escape (and its inverse on teardown) — this
        // is the one entry whose target state is `false`.
        stack.push_if(!session_options.text_cursor, Mode::TextCursor, false);
        stack.push_if(
            session_options.mouse_tracking,
            Mode::ButtonEventMouseTracking,
            true,
        );
        stack.push_if(session_options.mouse_tracking, Mode::SGRMouse, true);
        stack.push_if(session_options.focus_tracking, Mode::FocusTracking, true);
        stack.push_if(session_options.bracketed_paste, Mode::BracketedPaste, true);
        stack
    }

    /// Records that `mode` should end up `is_on` after setup — but only when
    /// `is_enabled`, so the caller reads as a straight list of the options.
    fn push_if(&mut self, is_enabled: bool, mode: Mode, is_on: bool) {
        if is_enabled {
            self.push((mode, is_on));
        }
    }

    /// Applies every change in order. The caller flushes.
    fn apply(&self, out: &mut impl Write) -> io::Result<()> {
        self
            .iter()
            .try_for_each(|&(mode, on)| Self::escape_mode(mode, on, out))
    }

    /// The exact inverse of [`apply`](Self::apply): every change reversed, in
    /// reverse order. Best-effort — keeps going past a write error and returns
    /// the first one, since teardown must attempt every step.
    fn teardown(&self, out: &mut impl Write) -> io::Result<()> {
        let mut result = Ok(());
        for &(mode, on) in self.iter().rev() {
            let r = Self::escape_mode(mode, !on, out);
            if result.is_ok() {
                result = r;
            }
        }
        result
    }

    fn escape_mode(mode: Mode, on: bool, w: &mut impl Write) -> io::Result<()> {
        use ansi::Write;
        if on {
            w.write_escape(mode.set())
        } else {
            w.write_escape(mode.reset())
        }
    }
}
