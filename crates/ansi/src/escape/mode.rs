use crate::Escape;
use crate::{Mode, ModeKind, ModeSetting};
use derive_more::Deref;
use std::io;
use std::io::Write;

#[derive(Copy, Debug)]
#[derive_const(Clone, Eq, PartialEq)]
pub enum ModeControl {
    Set(Mode),
    Reset(Mode),
    Request(Mode),
    Report(Mode, ModeSetting),
}

impl Escape for ModeControl {
    fn escape(&self, w: &mut dyn Write) -> io::Result<()> {
        match self {
            ModeControl::Set(mode) => match mode.kind() {
                ModeKind::Ansi => write!(w, "\x1B[{}h", mode),
                ModeKind::Dec => write!(w, "\x1B[?{}h", mode),
            },
            ModeControl::Reset(mode) => match mode.kind() {
                ModeKind::Ansi => write!(w, "\x1B[{}l", mode),
                ModeKind::Dec => write!(w, "\x1B[?{}l", mode),
            },
            ModeControl::Request(mode) => match mode.kind() {
                ModeKind::Ansi => write!(w, "\x1B[{}$p", mode),
                ModeKind::Dec => write!(w, "\x1B[?{}$p", mode),
            },
            ModeControl::Report(mode, setting) => match mode.kind() {
                ModeKind::Ansi => write!(w, "\x1B[{};{}$y", mode, setting),
                ModeKind::Dec => write!(w, "\x1B[?{};{}$y", mode, setting),
            },
        }
    }
}
/// [SM] - Set Mode
///
/// Sets one or more terminal modes.
///
/// ## Format
///
/// **DEC Format:** CSI ? *Pd* [; *Pd* ...] **h**
///
/// **ANSI Format:** CSI *Pa* **;** *Ps* **h**
///
/// ## Parameters
/// - `Pd` are mode values from [`Mode`]
/// [`RM`]: <https://vt100.net/docs/vt510-rm/SM.html>
#[derive(Copy, Debug, Deref)]
#[derive_const(Clone, Eq, PartialEq)]
#[repr(transparent)]
pub struct SetMode(pub Mode);

const impl SetMode {
    #[inline]
    #[must_use]
    pub fn value(&self) -> &Mode {
        &self.0
    }
}

impl Escape for SetMode {
    fn escape(&self, w: &mut dyn io::Write) -> io::Result<()> {
        match self.kind() {
            ModeKind::Ansi => write!(w, "\x1B[{}h", self.0),
            ModeKind::Dec => write!(w, "\x1B[?{}h", self.0),
        }
    }
}

pub type SM = SetMode;

/// [RM] - Reset Mode
///
/// Resets one or more terminal modes.
///
/// ## Format
///
/// **DEC Format:** CSI ? *Pd* [; *Pd* ...] **l**
///
/// ## Parameters
/// - `Pd` are DEC mode values from [`DecMode`]
///
/// This control function resets one or more DEC modes. You cannot reset ANSI
/// and DEC modes with the same RM sequence.
///
/// ## Examples
///
/// The following sequence resets (Hebrew) keyboard mapping (DECHEBM) and Hebrew encoding mode (DECHEM):
///
/// ```text
/// CSI ? 34; 36 l
/// ```
///
/// - 34 indicates (Hebrew) keyboard mapping
/// - 36 indicates Hebrew encoding mode
///
/// ## Programming Tip
/// Applications can use the SM and RM functions to restore any number of VT510 modes to a desired state.
/// See the Report Mode (DECRPM) section in this chapter for details.
///
/// [`RM`]: https://vt100.net/docs/vt510-rm/RM.html
#[derive(Copy, Debug, Deref)]
#[derive_const(Clone, Eq, PartialEq)]
#[repr(transparent)]
pub struct ResetMode(pub Mode);

impl Escape for ResetMode {
    fn escape(&self, w: &mut dyn io::Write) -> io::Result<()> {
        match self.kind() {
            ModeKind::Ansi => write!(w, "\x1B[{}l", self.0),
            ModeKind::Dec => write!(w, "\x1B[?{}l", self.0),
        }
    }
}

pub type RM = ResetMode;

/// [DECRPM] - Report Mode - Terminal To Host
///
/// Reports the terminal mode in response to a request mode (DECRQM) function.
/// In the response DECRPM informs the host if a certain mode is set (SM—Set Mode)
/// or reset (RM—Reset Mode).
///
/// ## Format
///
/// **ANSI Modes:** CSI *Pa* **;** *Ps* **$** y
/// **DEC Modes:** CSI **?** *Pd* **;** *Ps* **$** y
///
/// ## Parameters
/// - `Pa` is [`AnsiMode`] (for ANSI modes)
/// - `Pd` is [`DecMode`] (for DEC modes)
/// - `Ps` is [`ModeSetting`]
///
/// ## Programming Tip
/// Applications can use the information in the DECRPM report to save the current
/// mode settings. Later, the application can restore the mode settings that were
/// saved.
///
/// This operation is useful for applications that need to temporarily change
/// some of the terminal's mode settings. When the application is finished, it
/// can restore the mode settings that were in effect before the application
/// changed them.
///
/// [`DECRPM`]: https://vt100.net/docs/vt510-rm/DECRPM.html
#[derive(Copy, Debug, Deref)]
#[derive_const(Clone, Eq, PartialEq)]
pub struct ReportMode(#[deref] pub Mode, pub ModeSetting);

impl ReportMode {
    #[inline]
    #[must_use]
    pub fn mode(&self) -> &Mode {
        &self.0
    }

    #[inline]
    #[must_use]
    pub fn setting(&self) -> &ModeSetting {
        &self.1
    }
}

impl Escape for ReportMode {
    fn escape(&self, w: &mut dyn io::Write) -> io::Result<()> {
        match self.kind() {
            ModeKind::Ansi => write!(w, "\x1B[{};{}$y", self.0, self.1),
            ModeKind::Dec => write!(w, "\x1B[?{};{}$y", self.0, self.1),
        }
    }
}

pub type DECRPM = ReportMode;
