//! The terminal *session*: everything that must be set up before drawing
//! and — crucially — undone afterwards, no matter how the program exits.
//!
//! [`Terminal::enter`] applies the requested [`Options`] (raw mode, the
//! alternate screen, cursor visibility, mouse/focus/paste reporting) and
//! returns an RAII [`Terminal`] whose `Drop` reverses them in reverse
//! order. A process-wide panic hook restores the *most recent* session
//! before the default hook prints, so a panic message lands on the normal
//! screen with a visible cursor instead of vanishing into the alternate
//! screen. (`Drop` alone can't do that: it runs after the message is
//! printed, and never under `panic = "abort"`.)

use ansi::{Mode, Reset, Set, escape};
use geometry::Size;
use parking_lot::Mutex;
use rustix::termios::{OptionalActions, Termios, isatty, tcgetattr, tcgetwinsize, tcsetattr};
use std::fs::File;
use std::io::{self, Write};
use std::sync::{Arc, Once, Weak};
use utils::slot;

/// What [`Terminal::enter`] sets up. Defaults to the standard fullscreen
/// TUI session: raw mode, alternate screen, hidden cursor; reporting
/// modes (mouse, focus, bracketed paste) opt in.
#[derive(Debug, Clone)]
pub struct Options {
    raw: bool,
    alt_screen: bool,
    hide_cursor: bool,
    mouse: bool,
    focus: bool,
    bracketed_paste: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            raw: true,
            alt_screen: true,
            hide_cursor: true,
            mouse: false,
            focus: false,
            bracketed_paste: false,
        }
    }
}

impl Options {
    /// Termios raw mode: no echo, no line buffering, no signal keys.
    pub fn raw(mut self, on: bool) -> Self {
        self.raw = on;
        self
    }

    /// The alternate screen buffer (DEC 1049: saves the cursor, switches,
    /// clears; leaving restores the primary screen and cursor).
    pub fn alt_screen(mut self, on: bool) -> Self {
        self.alt_screen = on;
        self
    }

    /// Hide the text cursor while the session runs.
    pub fn hide_cursor(mut self, on: bool) -> Self {
        self.hide_cursor = on;
        self
    }

    /// Button-event mouse tracking with SGR encoding (DEC 1002 + 1006).
    pub fn mouse(mut self, on: bool) -> Self {
        self.mouse = on;
        self
    }

    /// Focus in/out reporting (DEC 1004).
    pub fn focus(mut self, on: bool) -> Self {
        self.focus = on;
        self
    }

    /// Bracketed paste (DEC 2004).
    pub fn bracketed_paste(mut self, on: bool) -> Self {
        self.bracketed_paste = on;
        self
    }

    pub fn enter(self) -> io::Result<Terminal> {
        Terminal::enter(self)
    }
}

/// The set-up state a session must undo: the saved termios and every mode
/// it flipped, in order. Shared between the [`Terminal`]'s `Drop` and the
/// panic hook; [`restore`](Self::restore) is idempotent so whoever gets
/// there first wins and the other is a no-op.
struct Restore {
    file: File,
    termios: Option<Termios>,
    /// `(mode, was_set)` in setup order; teardown walks it in reverse,
    /// writing the opposite of what setup wrote.
    modes: Vec<(Mode, bool)>,
    done: bool,
}

impl Restore {
    fn restore(&mut self) -> io::Result<()> {
        if self.done {
            return Ok(());
        }
        self.done = true;

        let mut result = Ok(());
        let mut w = &self.file;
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
            && let Err(e) = tcsetattr(&self.file, OptionalActions::Flush, &original)
            && result.is_ok()
        {
            result = Err(e.into());
        }
        result
    }
}

slot!(PanicRestore, Weak<Mutex<Restore>>);

/// Restores the most recently entered session before the panic message
/// prints. Installed once per process, on first [`Terminal::enter`].
fn install_panic_hook() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if let Some(restore) = PanicRestore::lock().take().and_then(|weak| weak.upgrade()) {
                let _ = restore.lock().restore();
            }
            previous(info);
        }));
    });
}

/// An entered terminal session (see the module docs). Also the session's
/// writer: `io::Write` goes to the controlling TTY, so it slots directly
/// into a `Runtime` — or hand a [`writer`](Self::writer) handle elsewhere.
pub struct Terminal {
    file: File,
    restore: Arc<Mutex<Restore>>,
}

impl Terminal {
    /// [`Options::default`], to be customized and [`enter`](Options::enter)ed.
    pub fn options() -> Options {
        Options::default()
    }

    /// Enters a session on stdout if it is a terminal (the usual case,
    /// and what redirection expects), falling back to the controlling
    /// terminal (`/dev/tty`). On error, anything already set up is
    /// undone before returning.
    pub fn enter(options: Options) -> io::Result<Terminal> {
        let stdout = rustix::stdio::stdout();
        let file = if isatty(stdout) {
            File::from(stdout.try_clone_to_owned()?)
        } else {
            File::options().read(true).write(true).open("/dev/tty")?
        };
        let mut restore = Restore {
            file: file.try_clone()?,
            termios: None,
            modes: Vec::new(),
            done: false,
        };

        if let Err(e) = setup(&mut restore, &options) {
            let _ = restore.restore();
            return Err(e);
        }

        let restore = Arc::new(Mutex::new(restore));
        install_panic_hook();
        *PanicRestore::lock() = Some(Arc::downgrade(&restore));

        Ok(Terminal { file, restore })
    }

    /// The viewport size in cells, queried live.
    pub fn size(&self) -> io::Result<Size> {
        let size = tcgetwinsize(&self.file)?;
        Ok(Size::new(size.ws_col, size.ws_row))
    }

    /// An independent write handle to the session's TTY (a dup'd fd), for
    /// when the `Terminal` itself can't be handed over.
    pub fn writer(&self) -> io::Result<File> {
        self.file.try_clone()
    }

    /// Tears the session down now instead of at drop. Idempotent.
    pub fn restore(&mut self) -> io::Result<()> {
        self.restore.lock().restore()
    }
}

fn setup(restore: &mut Restore, options: &Options) -> io::Result<()> {
    if options.raw {
        let original = tcgetattr(&restore.file)?;
        let mut raw = original.clone();
        raw.make_raw();
        tcsetattr(&restore.file, OptionalActions::Flush, &raw)?;
        restore.termios = Some(original);
    }

    let mut modes = Vec::new();
    if options.alt_screen {
        modes.push((Mode::SaveCursorAndAlternate, true));
    }
    if options.hide_cursor {
        modes.push((Mode::TextCursorEnable, false));
    }
    if options.mouse {
        modes.push((Mode::ButtonEventMouseTracking, true));
        modes.push((Mode::SGRMouse, true));
    }
    if options.focus {
        modes.push((Mode::FocusTracking, true));
    }
    if options.bracketed_paste {
        modes.push((Mode::BracketedPaste, true));
    }

    let mut w = &restore.file;
    for &(mode, set) in &modes {
        // Record before writing: a failed write may still have reached
        // the terminal, so teardown must attempt the inverse regardless.
        restore.modes.push((mode, set));
        if set {
            escape!(&mut w, Set(mode))?;
        } else {
            escape!(&mut w, Reset(mode))?;
        }
    }
    w.flush()
}

impl io::Write for Terminal {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // Best-effort teardown; the panic hook may already have run it.
        let _ = self.restore.lock().restore();
    }
}
