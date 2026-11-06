use crate::Escape;
use crate::{Mode, ModeKind, Setting};
use derive_more::Deref;
use std::io;
use std::io::Write;

/// [SM](https://vt100.net/docs/vt510-rm/SM.html) — Set Mode
///
/// Sets one or more terminal modes. Which family is addressed depends on
/// the kind of the inner [`Mode`]:
///
/// ## Format
///
/// **DEC Format:** CSI ? *Pd* **h**
///
/// **ANSI Format:** CSI *Pa* **h**
///
/// ## Parameters
/// - `Pa`/`Pd` are mode values from [`Mode`].
#[derive(Copy, Debug, Deref)]
#[derive_const(Clone, Eq, PartialEq)]
#[repr(transparent)]
pub struct SetMode(pub Mode);

const impl SetMode {
    /// The mode being set.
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

/// The DEC short name for [`SetMode`].
pub type SM = SetMode;

/// [RM](https://vt100.net/docs/vt510-rm/RM.html) — Reset Mode
///
/// Resets one or more terminal modes. Which family is addressed depends on
/// the kind of the inner [`Mode`] — a single RM sequence can only address
/// ANSI or DEC modes, never both.
///
/// ## Format
///
/// **DEC Format:** CSI ? *Pd* **l**
///
/// **ANSI Format:** CSI *Pa* **l**
///
/// ## Parameters
/// - `Pa`/`Pd` are mode values from [`Mode`].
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

/// The DEC short name for [`ResetMode`].
pub type RM = ResetMode;

/// [DECRPM](https://vt100.net/docs/vt510-rm/DECRPM.html) — Report Mode
/// (Terminal to Host)
///
/// Reports the state of a terminal mode, informing the host whether a
/// certain mode is set or reset. Applications can use DECRPM reports to
/// save the current mode settings and restore them later.
///
/// ## Format
///
/// **ANSI Modes:** CSI *Pa* **;** *Ps* **$** y
/// **DEC Modes:** CSI **?** *Pd* **;** *Ps* **$** y
///
/// ## Parameters
/// - `Pa`/`Pd` is the mode from [`Mode`] (ANSI or DEC depending on kind).
/// - `Ps` is the [`Setting`].
#[derive(Copy, Debug, Deref)]
#[derive_const(Clone, Eq, PartialEq)]
pub struct ReportMode(#[deref] pub Mode, pub Setting);

impl ReportMode {
    /// The mode being reported.
    #[inline]
    #[must_use]
    pub fn mode(&self) -> &Mode {
        &self.0
    }

    /// The reported state of the mode.
    #[inline]
    #[must_use]
    pub fn setting(&self) -> &Setting {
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

/// The DEC short name for [`ReportMode`].
pub type DECRPM = ReportMode;

/// [DECRQM](https://vt100.net/docs/vt510-rm/DECRQM.html) — Request Mode
/// (Host to Terminal)
///
/// Requests the terminal to report the current state of a mode. The
/// terminal responds with a [`ReportMode`] (DECRPM) sequence.
///
/// ## Format
///
/// **ANSI Modes:** CSI *Pa* **$** p
/// **DEC Modes:** CSI **?** *Pd* **$** p
///
/// ## Parameters
/// - `Pa`/`Pd` is the mode from [`Mode`] (ANSI or DEC depending on kind).
///
/// ## Response
/// The terminal will respond with [`ReportMode`] (DECRPM) containing the
/// requested mode and its current [`Setting`].
#[derive(Copy, Debug, Deref)]
#[derive_const(Clone, Eq, PartialEq)]
pub struct RequestMode(#[deref] pub Mode);

impl RequestMode {
    /// The mode being requested.
    #[inline]
    #[must_use]
    pub fn mode(&self) -> &Mode {
        &self.0
    }
}

impl Escape for RequestMode {
    fn escape(&self, w: &mut dyn io::Write) -> io::Result<()> {
        match self.kind() {
            ModeKind::Ansi => write!(w, "\x1B[{}$p", self.0),
            ModeKind::Dec => write!(w, "\x1B[?{}$p", self.0),
        }
    }
}

/// The DEC short name for [`RequestMode`].
pub type DECRQM = RequestMode;
