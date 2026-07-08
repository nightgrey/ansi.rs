//! The terminal *session*: everything that must be set up before drawing
//! and — crucially — undone afterwards, no matter how the program exits.
//!
//! [`TerminalSession::new`] applies the requested [`SessionOptions`] (raw
//! mode, the alternate screen, cursor visibility, mouse/focus/paste
//! reporting) and returns an RAII [`TerminalSession`] whose `Drop` reverses
//! them in reverse order. A process-wide panic hook restores the terminal
//! before the default hook prints, so a panic message lands on the normal
//! screen with a visible cursor instead of vanishing into the alternate
//! screen. (`Drop` alone can't do that: it runs after the message is
//! printed, and never under `panic = "abort"`.)
//!
//! The data needed to restore (the original termios + which modes were set)
//! lives in [`PanicSlot`], a static the panic hook can reach without going
//! through the live `TerminalSession`. It holds no [`SessionLock`] — the
//! lock is `TerminalSession`'s alone, never duplicated, so there is exactly
//! one lock per successfully-created session and releasing it always means
//! the session is actually gone. `PanicSlot` is consumed with
//! [`Option::take`] by [`cleanup`], so whichever caller — `Drop`, an
//! explicit [`cleanup`](TerminalSession::cleanup), or the panic hook — gets
//! there first performs the restore, and the other is a no-op.

use crate::raw_mode::{disable_raw, enable_raw};
use crate::tty::tty;
use ansi::{Mode, Reset, Set, escape};
use geometry::Size;
use parking_lot::Mutex;
use rustix::termios::{Termios, tcgetwinsize};
use std::fs::File;
use std::io::{self, Write as _};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use utils::slot;

/// The data needed to restore the terminal: the saved termios and every
/// mode that was set, in setup order (undone in reverse). Plain data —
/// deliberately holds no [`SessionLock`], so it can be freely duplicated
/// into [`PanicSlot`] without granting a second exclusive-session claim.
struct PanicLock {
    out: File,
    termios: Termios,
    modes: Vec<(Mode, bool)>,
}

impl PanicLock {
    fn cleanup(mut self) -> io::Result<()> {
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
            result = Err(e);
        }
        result
    }
}

slot!(PanicSlot, PanicLock);

/// Restores the terminal if a restore is still pending, and clears the
/// slot either way. Called from `Drop`, an explicit `cleanup()`, and the
/// panic hook — `Option::take` makes every call after the first a no-op.
fn cleanup() -> io::Result<()> {
    match PanicSlot::lock().take() {
        Some(lock) => lock.cleanup(),
        None => Ok(()),
    }
}

/// An entered terminal session (see the module docs). Also the session's
/// writer: `io::Write` goes to the controlling TTY, so it slots directly
/// into a `Runtime` — or hand a [`writer`](Self::as_inner) handle elsewhere.
///
/// Deliberately not `Clone`: it uniquely owns the process's terminal-session
/// lock, and cloning a lock isn't cloning — it's a second lock that thinks
/// it's the only one.
#[derive(Debug)]
pub struct TerminalSession {
    out: File,
    // Held only for its `Drop` side effect (releasing process-wide
    // exclusivity) — restore data lives in `PanicSlot`, not here.
    lock: Option<SessionLock>,
}

impl TerminalSession {
    pub fn new(options: SessionOptions) -> io::Result<Self> {
        install_panic_hook();

        let lock = SessionLock::acquire()?;
        let mut out = tty()?;
        let termios = enable_raw(&out)?;
        let mut modes = vec![];

        if options.alternate_screen {
            modes.push((Mode::AlternateScreenSaveCursor, true));
        }

        // Unlike the other modes, the terminal starts with the cursor
        // *visible* — hiding it is the deviation that needs an escape (and
        // an inverse on teardown), so this guard is flipped vs. the rest.
        if !options.text_cursor {
            modes.push((Mode::TextCursor, false));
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

        PanicSlot::set(PanicLock { out: out.try_clone()?, termios, modes });

        Ok(TerminalSession { out, lock: Some(lock) })
    }

    /// The viewport size in cells, queried live.
    pub fn size(&self) -> io::Result<Size> {
        let size = tcgetwinsize(&self.out)?;
        Ok(Size::new(size.ws_col, size.ws_row))
    }

    /// An independent write handle to the session's TTY (a dup'd fd), for
    /// when the `TerminalSession` itself can't be handed over.
    pub fn as_inner(&self) -> io::Result<File> {
        self.out.try_clone()
    }

    /// Tears the session down now instead of at drop. Idempotent — safe to
    /// call explicitly and then let `Drop` run.
    pub fn cleanup(&mut self) -> io::Result<()> {
        cleanup()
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

impl Drop for TerminalSession {
    fn drop(&mut self) {
        // Best-effort teardown; the panic hook may already have run it.
        let _ = self.cleanup();
    }
}

/// What [`TerminalSession::new`] sets up. Defaults to the standard fullscreen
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

/// Restores the terminal before the panic message prints. Installed once
/// per process, on first [`TerminalSession::new`].
fn install_panic_hook() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = cleanup();
            previous(info);
        }));
    });
}

static SESSION_LOCKED: AtomicBool = AtomicBool::new(false);

/// Guards process-wide exclusivity: only one [`TerminalSession`] may be
/// active at a time. Deliberately **not** `Clone` — the point of this type
/// is that its existence uniquely means "a session is active", and a clone
/// would be a second guard independently allowed to release the flag while
/// the original session is still alive.
#[derive(Debug)]
struct SessionLock;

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
