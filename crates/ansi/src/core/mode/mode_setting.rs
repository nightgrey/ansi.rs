use crate::Escape;
use std::fmt;
use std::fmt::Display;

/// Mode Setting
///
/// Indicates the mode setting for [`AnsiMode`] and [`DecMode`]s.
#[derive(Default, Copy, Debug, Hash)]
#[derive_const(Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum ModeSetting {
    /// Not recognized
    #[default]
    NotRecognized = 0,
    /// Set
    Set = 1,
    /// Reset
    Reset = 2,
    /// Permanently set
    PermanentlySet = 3,
    /// Permanently reset
    PermanentlyReset = 4,
}

const impl ModeSetting {
    #[must_use]
    pub fn is_not_recognized(&self) -> bool {
        matches!(self, Self::NotRecognized)
    }

    #[must_use]
    pub fn is_set(&self) -> bool {
        matches!(self, Self::Set | Self::PermanentlySet)
    }

    #[must_use]
    pub fn is_permanently_set(&self) -> bool {
        matches!(self, Self::PermanentlySet)
    }

    #[must_use]
    pub fn is_reset(&self) -> bool {
        matches!(self, Self::Reset | Self::PermanentlyReset)
    }

    #[must_use]
    pub fn is_permanently_reset(&self) -> bool {
        matches!(self, Self::PermanentlyReset)
    }
}

impl Display for ModeSetting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", *self as u8)
    }
}

impl Escape for ModeSetting {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        write!(w, "{}", *self as u8)
    }
}
