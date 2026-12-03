//! Terminal session lifecycle.
//!
//! A [`Session`] is an exclusive claim on the controlling terminal while it is
//! alive. [`Session::try_new`] switches the terminal into the modes described
//! by its [`SessionOptions`] and records how to undo them; the terminal is
//! restored on drop, on an explicit [`Session::teardown`](crate::teardown), or
//! from the panic hook.
//!
//! Only one session can exist at a time, enforced by a process-wide latch: a
//! second [`Session::try_new`] fails with [`io::ErrorKind::ResourceBusy`]
//! instead of silently taking over the first session's undo action.
//!
//! ```no_run
//! use terminal::{Session, SessionOptions};
//!
//! # fn main() -> std::io::Result<()> {
//! let mut session = Session::try_new(SessionOptions::default())?;
//! let size = session.try_size()?;
//! # let _ = size;
//! # Ok(())
//! # }
//! ```

use crate::{FdOps, TtyOps};
use crate::{TtyRaw, teardown};
use ansi::{Kitty, Mode, Modes, ResetMode, SetMode, Setting, Write as _};
use derive_more::Deref;
use geometry::Size;
use std::fmt::Arguments;
use std::io::{self, BufWriter, Write};
use std::io::{ErrorKind, IsTerminal};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, RawFd};
use std::sync::atomic::{AtomicBool, Ordering};
/// Whether a live session holds the terminal.
static LATCHED: AtomicBool = AtomicBool::new(false);

/// The process-wide claim that makes [`Session`] exclusive.
///
/// Sessions write terminal state that only one owner can restore — raw mode,
/// the alternate screen, the mode set — and they all restore it through the
/// single teardown action. Two live sessions would overwrite each other's undo
/// action, so the second one could restore neither its own nor the first's
/// state. Acquiring the latch turns that into a construction error.
#[derive(Debug)]
struct Latch;

impl Latch {
    fn try_acquire() -> io::Result<Self> {
        if LATCHED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(io::Error::new(
                ErrorKind::ResourceBusy,
                "a terminal session is already active",
            ));
        }

        Ok(Self)
    }
}

impl Drop for Latch {
    fn drop(&mut self) {
        LATCHED.store(false, Ordering::Release);
    }
}

/// An exclusive, restorable terminal session.
///
/// Constructing a session applies raw mode and the [`SessionOptions`] mode set,
/// and arms a teardown that restores the terminal. The session holds an owned
/// handle to the tty and is the natural [`Write`] target for its
/// lifetime.
///
/// Input does not live here: reads go through the process-wide listener
/// ([`events`](crate::events::handler)), so a session and the application never
/// race for the same keystrokes.
#[derive(Debug)]
pub struct Session {
    /// The state the session was created with.
    options: SessionOptions,
    /// Buffered output. Frames are written through here, so call
    /// [`flush`](Write::flush) when the bytes have to be visible now.
    fd: BufWriter<TtyRaw>,
    latch: Latch,
}

impl Session {
    /// Opens an exclusive session with `options`.
    ///
    /// On success the terminal is in raw mode with the option modes applied;
    /// they are undone on drop. On failure the terminal is left exactly as it
    /// was found: anything already applied is rolled back before returning the
    /// error.
    ///
    /// # Errors
    ///
    /// Returns [`io::ErrorKind::ResourceBusy`] if another session is already
    /// live, and the underlying error if the terminal cannot be opened or put
    /// into the requested state.
    pub fn try_new(options: SessionOptions) -> io::Result<Self> {
        Self::try_with(TtyRaw::try_new()?, options)
    }

    /// Opens an exclusive session on an already-open terminal handle.
    ///
    /// This is the seam for tests and for callers that opened the terminal
    /// themselves (with [`TtyRaw::try_open`], say) and want the session to own
    /// it afterwards. [`try_new`](Self::try_new) is this with a handle it opens
    /// itself.
    ///
    /// # Errors
    ///
    /// As [`try_new`](Self::try_new).
    pub fn try_with(fd: impl AsFd, options: SessionOptions) -> io::Result<Self> {
        let latch = Latch::try_acquire()?;
        let mut fd = TtyRaw::try_with(fd)?;
        {
            let previous = fd.get_attributes()?;
            let reverse = options.reverse();
            let has_kitty = options.kitty.is_some();
            let mut undo = fd.try_clone()?;

            // Armed *before* applying, so a failure part-way through `apply` is
            // still recoverable: resetting a mode that was never set is a harmless
            // no-op.
            teardown::set_action(move || {
                // Pop the kitty stack *before* the modes: the stack is per screen,
                // and resetting the alternate screen switches which one is active.
                if has_kitty {
                    // Pop exactly one level. `KittyKeyboardProtocol::Pop` takes the
                    // flags to pop and encodes their *bit count*, so it cannot say
                    // "one" once two flags are set.
                    let _ = undo.write_all(b"\x1b[<u");
                }

                let _ = undo.write_escape(&reverse);
                let _ = undo.flush();

                undo.set_attributes(&previous)
            });
        }

        if let Err(error) = {
            fd.make_raw()?;
            fd.write_escape(&options.modes)?;

            if options.kitty.is_some() {
                fd.write_escape(options.kitty.push())?;
            }

            fd.flush()
        } {
            // This session will never be constructed, so nothing would run the
            // undo action; a half-applied mode set is worse than the error.
            let _ = teardown::run();
            return Err(error);
        }

        Ok(Self {
            options,
            fd: BufWriter::new(fd),
            latch,
        })
    }

    /// The terminal window size, in columns and rows.
    ///
    /// # Errors
    ///
    /// Returns the error from the `TIOCGWINSZ` query.
    pub fn try_size(&self) -> io::Result<Size> {
        FdOps::try_size(self)
    }

    pub fn modes(&self) -> &Modes {
        &self.options.modes
    }

    pub fn modes_mut(&mut self) -> &mut Modes {
        &mut self.options.modes
    }

    pub fn kitty(&self) -> &Kitty {
        &self.options.kitty
    }

    pub fn kitty_mut(&mut self) -> &mut Kitty {
        &mut self.options.kitty
    }

    #[inline]
    pub fn set(&mut self, mode: Mode) -> io::Result<Option<Setting>> {
        let result = self.modes_mut().set(mode);
        self.write_escape(SetMode(mode)).map(|_| result)
    }

    #[inline]
    pub fn reset(&mut self, mode: Mode) -> io::Result<Option<Setting>> {
        let result = self.modes_mut().reset(mode);
        self.write_escape(ResetMode(mode)).map(|_| result)
    }

    #[inline]
    pub fn contains(&self, mode: Mode) -> bool {
        self.modes().contains(mode)
    }

    #[inline]
    pub fn is_set(&self, mode: Mode) -> bool {
        self.modes().is_set(mode)
    }

    #[inline]
    pub fn is_reset(&self, mode: Mode) -> bool {
        self.modes().is_reset(mode)
    }

    #[inline]
    pub fn is_none_or_reset(&self, mode: Mode) -> bool {
        self.modes().is_none_or_reset(mode)
    }

    /// Enters the alternate screen, if not already there.
    ///
    /// The alternate screen is what a fullscreen viewport wants: the cursor and
    /// the screen contents are restored on the way out, so the shell prompt
    /// comes back to where it was.
    pub fn enter_alternate_screen(&mut self) -> io::Result<()> {
        if self.is_set(Mode::AlternateScreen) {
            return Ok(());
        }

        self.set(Mode::AlternateScreen)?;
        self.flush()
    }

    /// Leaves the alternate screen, if currently on it.
    ///
    /// An inline band lives on the main screen, beside the scrollback, so
    /// switching to one has to leave the alternate screen first.
    pub fn exit_alternate_screen(&mut self) -> io::Result<()> {
        if self.is_none_or_reset(Mode::AlternateScreen) {
            return Ok(());
        }

        self.reset(Mode::AlternateScreen)?;
        self.flush()?;

        Ok(())
    }
}

impl Default for Session {
    /// Opens a session with [`SessionOptions::default`].
    ///
    /// # Panics
    ///
    /// Panics if the session cannot be opened. Prefer [`Session::try_new`].
    fn default() -> Self {
        Self::try_new(SessionOptions::default()).expect("failed to open a terminal session")
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Best effort: the terminal may already be gone, and a panic from a
        // destructor would abort the process when it unwinds.
        let _ = teardown::run();
    }
}
impl AsFd for Session {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.get_ref().as_fd()
    }
}

impl AsRawFd for Session {
    fn as_raw_fd(&self) -> RawFd {
        self.fd.get_ref().as_raw_fd()
    }
}

impl Write for Session {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.fd.write(buf)
    }

    #[inline]
    fn write_fmt(&mut self, args: Arguments<'_>) -> io::Result<()> {
        self.fd.write_fmt(args)
    }

    #[inline]
    fn write_vectored(&mut self, bufs: &[std::io::IoSlice<'_>]) -> io::Result<usize> {
        self.fd.write_vectored(bufs)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.fd.flush()
    }

    #[inline]
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.fd.write_all(buf)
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
///
/// ```no_run
/// use terminal::{Session, SessionOptions};
///
/// # fn main() -> std::io::Result<()> {
/// // A plain session: raw mode, nothing else.
/// let session = Session::try_new(SessionOptions::empty())?;
/// # drop(session);
///
/// // A fullscreen TUI with mouse reporting but no bracketed paste.
/// let session = Session::try_new(SessionOptions::default().bracketed_paste(false))?;
/// # drop(session);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deref)]
pub struct SessionOptions {
    #[deref]
    modes: Modes,
    kitty: Kitty,
}

impl SessionOptions {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn empty() -> Self {
        Self {
            modes: Modes::new(),
            kitty: Kitty::None,
        }
    }

    /// Sets `mode` when `value` is `true`, and stops touching it when `false`.
    #[must_use]
    pub fn with(mut self, mode: Mode, value: bool) -> Self {
        if value {
            self.modes.insert(mode, Setting::Set);
        } else {
            self.modes.remove(mode);
        }

        self
    }


    pub fn with_modes<E: IntoIterator<Item = (Mode, Setting)>>(mut self, modes: E) -> Self {
        self.modes.extend(modes);
        self
    }
    /// Requests `flags` from the kitty keyboard protocol.
    ///
    /// The flags are pushed on construction and popped on teardown. Setting
    /// [`Kitty::None`] (the default) leaves the protocol — and any flags a
    /// parent application already pushed — untouched.
    #[must_use]
    pub fn with_kitty(mut self, flags: Kitty) -> Self {
        self.kitty = flags;
        self
    }

    /// Selects whether the alternate screen is entered (default: set).
    #[must_use]
    pub fn alternate_screen(mut self, value: bool) -> Self {
        self.with(Mode::AlternateScreen, value)
    }

    /// Selects whether the text cursor is shown (default: reset, i.e. hidden).
    #[must_use]
    pub fn text_cursor(mut self, value: bool) -> Self {
        self.with(Mode::TextCursor, value)
    }

    /// Enables or disables mouse tracking, including SGR reporting.
    ///
    /// This is the *chatty* form: it also enables
    /// [`Mode::AnyEventMouseTracking`], so motion is reported with no button
    /// held. The default set stops at
    /// [`Mode::ButtonEventMouseTracking`]; enable the extra mode deliberately.
    #[must_use]
    pub fn mouse_tracking(mut self, value: bool) -> Self {
        self.with(Mode::MouseTracking, value)
            .with(Mode::ButtonEventMouseTracking, value)
            .with(Mode::AnyEventMouseTracking, value)
            .with(Mode::SGRMouse, value)
    }

    /// Enables or disables focus in/out event reporting.
    #[must_use]
    pub fn focus_tracking(mut self, value: bool) -> Self {
        self.with(Mode::FocusTracking, value)
    }

    /// Enables or disables bracketed paste reporting.
    #[must_use]
    pub fn bracketed_paste(mut self, value: bool) -> Self {
        self.with(Mode::BracketedPaste, value)
    }

    /// The inverse of every mode, i.e. the sequence that undoes this set.
    fn reverse(&self) -> Modes {
        Modes::from_iter(self.modes.reverse())
    }
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            modes: Modes::from_iter([
                (Mode::MouseTracking, Setting::Set),
                (Mode::ButtonEventMouseTracking, Setting::Set),
                (Mode::SGRMouse, Setting::Set),
                (Mode::TextCursor, Setting::Reset),
                (Mode::BracketedPaste, Setting::Set),
            ]),
            kitty: Kitty::None,
        }
    }
}
impl Extend<(Mode, Setting)> for SessionOptions {
    fn extend<I: IntoIterator<Item = (Mode, Setting)>>(&mut self, iter: I) {
        self.modes.extend(iter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::PtyRaw;

    #[test]
    fn an_empty_option_set_touches_nothing() {
        let options = SessionOptions::empty();

        assert_eq!(options.len(), 0);
        assert_eq!(options.reverse().len(), 0);
        assert_eq!(options.kitty, Kitty::None);
    }

    #[test]
    fn new_is_the_standard_fullscreen_state() {
        let options = SessionOptions::new();

        assert_eq!(options, SessionOptions::default());
        assert!(options.is_reset(Mode::TextCursor));
        assert!(!options.is_set(Mode::AnyEventMouseTracking));
    }

    /// `mouse_tracking` is deliberately more aggressive than the default set.
    #[test]
    fn mouse_tracking_enables_all_motion() {
        let options = SessionOptions::default().mouse_tracking(true);

        assert!(options.is_set(Mode::AnyEventMouseTracking));
    }

    /// The latch is what makes a session *exclusive*: a second one would take
    /// over the first one's teardown action, restoring neither correctly.
    #[test]
    fn a_second_live_session_is_rejected() {
        let pty = PtyRaw::new();

        let first = Session::try_with(
            pty.try_clone_to_owned().expect("clone pty"),
            SessionOptions::empty(),
        )
        .expect("first session");

        let second = Session::try_with(
            pty.try_clone_to_owned().expect("clone pty"),
            SessionOptions::empty(),
        );

        assert_eq!(
            second
                .expect_err("the latch rejects a second session")
                .kind(),
            ErrorKind::ResourceBusy
        );

        // Dropping the first session releases the latch.
        drop(first);

        Session::try_with(
            pty.try_clone_to_owned().expect("clone pty"),
            SessionOptions::empty(),
        )
        .expect("a session can be opened again");
    }

    /// Screen switching is tracked, so entering or leaving twice is a no-op
    /// instead of a second escape sequence.
    #[test]
    fn switching_screens_is_tracked() {
        let pty = PtyRaw::new();

        let mut session = Session::try_with(
            pty.try_clone_to_owned().expect("clone pty"),
            SessionOptions::empty(),
        )
        .expect("session");

        assert!(!session.is_set(Mode::AlternateScreen));

        session.enter_alternate_screen().expect("enter");
        assert!(session.is_set(Mode::AlternateScreen));
        session.enter_alternate_screen().expect("enter again");

        session.exit_alternate_screen().expect("leave");
        assert!(!session.is_set(Mode::AlternateScreen));
        session.exit_alternate_screen().expect("leave again");
    }

    #[test]
    fn reverse_inverts_every_mode() {
        let options = SessionOptions::empty().with_modes([
            (Mode::AlternateScreen, Setting::Set),
            (Mode::TextCursor, Setting::Reset),
        ]);
        let reverse = options.reverse();

        assert_eq!(reverse.len(), options.len());
        assert!(reverse.is_set(Mode::TextCursor));
        assert!(reverse.is_reset(Mode::AlternateScreen));
    }
}
