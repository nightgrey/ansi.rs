//! The terminal *session*: everything that must be set up before drawing
//! and — crucially — undone afterwards, no matter how the program exits.
//!
//! [`TerminalSession::enter`] applies the requested [`SessionOptions`] (raw mode, the
//! alternate screen, cursor visibility, mouse/focus/paste reporting) and
//! returns an RAII [`TerminalSession`] whose `Drop` reverses them in reverse
//! order. A process-wide panic hook restores the *most recent* session
//! before the default hook prints, so a panic message lands on the normal
//! screen with a visible cursor instead of vanishing into the alternate
//! screen. (`Drop` alone can't do that: it runs after the message is
//! printed, and never under `panic = "abort"`.)

use std::collections::HashSet;
use crate::tty::tty;
use ansi::{Mode, Reset, Set, escape, Modes};
use geometry::Size;
use parking_lot::Mutex;
use rustix::termios::{OptionalActions, Termios, tcgetattr, tcgetwinsize, tcsetattr};
use std::fs::File;
use std::io::{self, Write as _};
use std::sync::{Arc, Once, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use utils::slot;
use crate::raw_mode::{disable_raw, enable_raw};

/// The set-up state a session must undo: the saved termios and every mode
/// it flipped, in order. Shared between the [`TerminalSession`]'s `Drop` and the
/// panic hook; [`restore`](Self::restore) is idempotent so whoever gets
/// there first wins and the other is a no-op.
struct TerminalState {
    out: File,
    termios: Option<Termios>,
    /// `(mode, was_set)` in setup order; teardown walks it in reverse,
    /// writing the opposite of what setup wrote.
    modes: Vec<(Mode, bool)>,
    done: bool,
}

impl TerminalState {
    fn restore(&mut self) -> io::Result<()> {
        if self.done {
            return Ok(());
        }
        self.done = true;

        let mut result = Ok(());
        let mut w = &self.out;
        for &(mode, was_set) in self.modes.iter().rev() {
            let r = if was_set {
                escape!(&mut w, Reset(mode))
            } else {
                escape!(&mut w, Set(mode))
            };
            if result.is_ok() {
                result = r;
            }
        }
        if let Err(e) = w.flush()
            && result.is_ok()
        {
            result = Err(e);
        }

        if let Some(original) = self.termios.take()
            && let Err(e) = tcsetattr(&self.out, OptionalActions::Flush, &original)
            && result.is_ok()
        {
            result = Err(e.into());
        }
        result
    }
}

/// An entered terminal session (see the module docs). Also the session's
/// writer: `io::Write` goes to the controlling TTY, so it slots directly
/// into a `Runtime` — or hand a [`writer`](Self::as_inner) handle elsewhere.
#[derive(Debug)]
pub struct TerminalSession {
    out: File,
    lock: Option<SessionLock>,
    modes: Vec<(Mode, bool)>,
    termios: Termios,
}

impl TerminalSession {
    pub fn new(options: SessionOptions) -> io::Result<Self> {
        install_panic_hook();

        let mut out = tty()?;
        let session_lock = SessionLock::acquire()?;
        let termios = enable_raw(&out)?;
        let mut modes = vec![];

        if options.alternate_screen {
            modes.push((Mode::AlternateScreenSaveCursor, true));
        }
        if options.text_cursor {
            modes.push((Mode::TextCursor, true));
        }
        if options.mouse_tracking {
            modes.push((Mode::ButtonEventMouseTracking, true));
            modes.push((Mode::SGRMouse, true));
        }
        if options.focus_tracking {
            modes.push((Mode::FocusTracking, true));
        }
        if options.bracketed_paste {
            modes.push((Mode::BracketedPaste, true));
        }

        for &(mode, set) in &modes {
            if set {
                escape!(&mut out, Set(mode))?;
            } else {
                escape!(&mut out, Reset(mode))?;
            }
        }

        out.flush()?;

        let session = TerminalSession { out, lock: Some(session_lock), modes, termios };

        PanicLock::set(session.clone());

        Ok(session)
    }
    /// The viewport size in cells, queried live.
    pub fn size(&self) -> io::Result<Size> {
        let size = tcgetwinsize(&self.out)?;
        Ok(Size::new(size.ws_col, size.ws_row))
    }

    /// An independent write handle to the session's TTY (a dup'd fd), for
    /// when the `Terminal` itself can't be handed over.
    pub fn as_inner(&self) -> io::Result<File> {
        self.out.try_clone()
    }

    /// Tears the session down now instead of at drop. Idempotent.
    pub fn cleanup(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        for &(mode, was_set) in self.modes.iter().rev() {
            let r = if was_set {
                escape!(&mut self.out, Reset(mode))
            } else {
                escape!(&mut self.out, Set(mode))
            };
            if result.is_ok() {
                result = r;
            }
        }
        if let Err(e) = self.out.flush()
            && result.is_ok()
        {
            result = Err(e);
        }

        if let Err(e) = disable_raw(&self.out, &self.termios)
            && result.is_ok()
        {
            result = Err(e.into());
        }
        result
    }

}

impl io::Write for TerminalSession {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.out.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

impl Clone for TerminalSession {
    fn clone(&self) -> Self {
        Self {
            out: self.out.try_clone().expect("TerminalSession::clone"),
            lock: self.lock.clone(),
            modes: self.modes.clone(),
            termios: self.termios.clone(),
        }
    }
}
impl Drop for TerminalSession {
    fn drop(&mut self) {
        // Best-effort teardown; the panic hook may already have run it.
        let _ = self.cleanup();
    }
}

/// What [`TerminalSession::enter`] sets up. Defaults to the standard fullscreen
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

    /// Enable Kitty keyboard protocol (pushes flags with `CSI > 15 u`).
    ///
    /// Uses the kitty protocol to report repeat/release events and disambiguate
    /// keys. This is optional and only supported by select terminals.
    pub kitty_keyboard: bool,

    /// Enable text cursor visibility (`CSI ? 25 h`).
    pub text_cursor: bool,

}

impl SessionOptions {
    pub fn alternate_screen(mut self, value: bool) -> Self {
        self.alternate_screen = value;
        self
    }
    pub fn text_cursor(mut self, value: bool) -> Self {
        self.text_cursor = value;
        self
    }
    pub fn mouse_tracking(mut self, value: bool) -> Self {
        self.mouse_tracking = value;
        self
    }
    pub fn focus_tracking(mut self, value: bool) -> Self {
        self.focus_tracking = value;
        self
    }
    pub fn bracketed_paste(mut self, value: bool) -> Self {
        self.bracketed_paste = value;
        self
    }
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            kitty_keyboard: false,
            alternate_screen: true,
            text_cursor: false,
            mouse_tracking: false,
            focus_tracking: false,
            bracketed_paste: false,
        }
    }
}

slot!(PanicLock,TerminalSession);

/// Restores the most recently entered session before the panic message
/// prints. Installed once per process, on first [`TerminalSession::enter`].
fn install_panic_hook() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if let Some(mut session) = PanicLock::lock().take() {
                let _ = session.cleanup();
            }
            previous(info);
        }));
    });
}

#[derive(Debug, Clone)]
struct SessionLock;
static SESSION_LOCKED: AtomicBool = AtomicBool::new(false);

impl SessionLock {
    fn acquire() -> io::Result<Self> {
        if SESSION_LOCKED
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(io::Error::other("Session already active"));
        }
        Ok(Self)
    }
}

impl Drop for SessionLock {
    fn drop(&mut self) {
       SESSION_LOCKED.store(false, Ordering::SeqCst);
    }
}
