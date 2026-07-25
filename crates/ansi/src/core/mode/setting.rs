use crate::Escape;
use std::fmt;
use std::fmt::Display;
use thiserror::Error;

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

    /// Returns the reverse of this mode setting.
    pub fn reverse(self) -> Self {
        match self {
            Self::NotRecognized => Self::NotRecognized,
            Self::Set => Self::Reset,
            Self::Reset => Self::Set,
            Self::PermanentlySet => Self::PermanentlyReset,
            Self::PermanentlyReset => Self::PermanentlySet,
        }
    }
}

impl From<bool> for ModeSetting {
    fn from(value: bool) -> Self {
        if value {
            Self::Set
        } else {
            Self::Reset
        }
    }
}

#[derive(Debug, Error)]
#[error("invalid mode setting")]
pub struct ParseModeSettingError;

impl TryFrom<u8> for ModeSetting {
    type Error = ParseModeSettingError;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ModeSetting::NotRecognized),
            1 => Ok(ModeSetting::Set),
            2 => Ok(ModeSetting::Reset),
            3 => Ok(ModeSetting::PermanentlySet),
            4 => Ok(ModeSetting::PermanentlyReset),
            _ => Err(ParseModeSettingError),
        }
    }
}

impl TryFrom<u16> for ModeSetting {
    type Error = ParseModeSettingError;
    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::try_from(value as u8)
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
