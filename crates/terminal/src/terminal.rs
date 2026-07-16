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
use ansi::{Mode, ResetMode, SetMode, escape};
use geometry::Size;
use rustix::termios::{Termios, tcgetwinsize};
use std::fs::File;
use std::io::{self, Write as _};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use utils::slot;

/// Writes the escape that puts `mode` into the `on` state. The one place the
/// set-vs-reset dispatch lives, shared by [`RestoreStack::apply`] (forward) and
/// [`RestoreStack::unwind`] (reverse, negated).
fn write_mode(out: &mut File, mode: Mode, on: bool) -> io::Result<()> {
    if on {
        escape!(out, SetMode(mode))
    } else {
        escape!(out, ResetMode(mode))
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
struct RestoreStack {
    modes: Vec<(Mode, bool)>,
}

impl RestoreStack {
    /// The ordered mode plan these options imply — the single source of truth
    /// mapping options to escapes, consumed by [`TerminalSession::new`]. Every
    /// option with an on-the-wire effect appears here exactly once, so a new
    /// option can't be added to the struct and silently do nothing.
    fn new(session_options: SessionOptions) -> Self {
        let mut stack = RestoreStack::default();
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

    /// Records that `mode` should end up `on` after setup — but only when
    /// `enabled`, so the caller reads as a straight list of the options.
    fn push_if(&mut self, enabled: bool, mode: Mode, on: bool) {
        if enabled {
            self.modes.push((mode, on));
        }
    }

    /// Applies every change in order. The caller flushes.
    fn apply(&self, out: &mut File) -> io::Result<()> {
        self.modes
            .iter()
            .try_for_each(|&(mode, on)| write_mode(out, mode, on))
    }

    /// The exact inverse of [`apply`](Self::apply): every change reversed, in
    /// reverse order. Best-effort — keeps going past a write error and returns
    /// the first one, since teardown must attempt every step.
    fn unwind(&self, out: &mut File) -> io::Result<()> {
        let mut result = Ok(());
        for &(mode, on) in self.modes.iter().rev() {
            let r = write_mode(out, mode, !on);
            if result.is_ok() {
                result = r;
            }
        }
        result
    }
}

/// Everything needed to restore the terminal from *outside* a live
/// `TerminalSession`: the saved termios, the mode stack to unwind, and a TTY
/// handle to write the undo sequences to. Plain data — deliberately holds no
/// [`SessionLock`], so it can be published to [`PanicSlot`] without granting a
/// second exclusive-session claim.
struct PanicRestore {
    out: File,
    termios: Termios,
    stack: RestoreStack,
}

impl PanicRestore {
    /// Unwinds the mode stack, flushes, then leaves raw mode — the mode resets
    /// must reach the terminal before the termios that framed them is gone.
    /// Every step runs; the first error is returned.
    fn restore(mut self) -> io::Result<()> {
        let modes = self.stack.unwind(&mut self.out);
        let flush = self.out.flush();
        let raw = disable_raw(&self.out, &self.termios);
        modes.and(flush).and(raw)
    }
}

slot!(PanicSlot, PanicRestore);

/// Restores the terminal if a restore is still pending, and clears the
/// slot either way. Called from `Drop`, an explicit `cleanup()`, and the
/// panic hook — `Option::take` makes every call after the first a no-op.
fn cleanup() -> io::Result<()> {
    match PanicSlot::lock().take() {
        Some(restore) => restore.restore(),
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
    lock: SessionLock,
}

impl TerminalSession {
    pub fn new(options: SessionOptions) -> io::Result<Self> {
        install_panic_hook();

        let lock = SessionLock::acquire()?;
        let mut out = tty()?;
        let termios = enable_raw(&out)?;
        let stack = RestoreStack::new(options);

        // Register the full restore *before* applying anything, so every
        // failure below — including a write error partway through `apply` — is
        // recoverable through `cleanup()`, which unwinds whatever the stack
        // describes (resetting a mode that setup never reached is a harmless
        // no-op at the terminal). The only fallible step that must precede
        // registration is the dup for the panic handle; if it fails, raw mode
        // is the sole change applied, so undo exactly that.
        let restore_out = match out.try_clone() {
            Ok(handle) => handle,
            Err(e) => {
                let _ = disable_raw(&out, &termios);
                return Err(e);
            }
        };
        PanicSlot::set(PanicRestore {
            out: restore_out,
            termios,
            stack: stack.clone(),
        });

        if let Err(e) = stack.apply(&mut out).and_then(|()| out.flush()) {
            let _ = cleanup();
            return Err(e);
        }

        Ok(TerminalSession { out, lock })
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
