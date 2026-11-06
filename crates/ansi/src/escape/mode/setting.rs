use crate::Escape;
use std::fmt;
use std::fmt::Display;
use thiserror::Error;

/// The state of a terminal mode, as reported in a DECRPM response.
#[derive(Default, Copy, Debug, Hash)]
#[derive_const(Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum Setting {
    /// The mode is not recognized by the terminal (DECRPM reports `0`).
    #[default]
    NotRecognized = 0,
    /// The mode is set.
    Set = 1,
    /// The mode is reset.
    Reset = 2,
    /// The mode is set and cannot be reset by the application.
    PermanentlySet = 3,
    /// The mode is reset and cannot be set by the application.
    PermanentlyReset = 4,
}

const impl Setting {
    /// `true` if the mode is not recognized by the terminal.
    #[must_use]
    pub fn is_not_recognized(&self) -> bool {
        matches!(self, Self::NotRecognized)
    }

    /// `true` if the mode is set, temporarily or permanently.
    #[must_use]
    pub fn is_set(&self) -> bool {
        matches!(self, Self::Set | Self::PermanentlySet)
    }

    /// `true` if the mode is set and cannot be reset.
    #[must_use]
    pub fn is_permanently_set(&self) -> bool {
        matches!(self, Self::PermanentlySet)
    }

    /// `true` if the mode is reset, temporarily or permanently.
    #[must_use]
    pub fn is_reset(&self) -> bool {
        matches!(self, Self::Reset | Self::PermanentlyReset)
    }

    /// `true` if the mode is reset and cannot be set.
    #[must_use]
    pub fn is_permanently_reset(&self) -> bool {
        matches!(self, Self::PermanentlyReset)
    }

    /// The reverse of this mode setting.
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

impl From<bool> for Setting {
    fn from(value: bool) -> Self {
        if value { Self::Set } else { Self::Reset }
    }
}

impl PartialEq<bool> for Setting {
    fn eq(&self, other: &bool) -> bool {
        match self {
            Setting::Set | Setting::PermanentlySet => true,
            Setting::Reset | Setting::PermanentlyReset | Setting::NotRecognized => false,
        }
    }
}

impl PartialEq<Setting> for bool {
    fn eq(&self, other: &Setting) -> bool {
        match other {
            Setting::Set | Setting::PermanentlySet => true,
            Setting::Reset | Setting::PermanentlyReset | Setting::NotRecognized => false,
        }
    }
}
/// An error returned when parsing a mode setting value that is out of range
/// (`0..=4`).
#[derive(Debug, Error)]
#[error("invalid mode setting")]
pub struct ParseModeSettingError;

impl TryFrom<u8> for Setting {
    type Error = ParseModeSettingError;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Setting::NotRecognized),
            1 => Ok(Setting::Set),
            2 => Ok(Setting::Reset),
            3 => Ok(Setting::PermanentlySet),
            4 => Ok(Setting::PermanentlyReset),
            _ => Err(ParseModeSettingError),
        }
    }
}

impl TryFrom<u16> for Setting {
    type Error = ParseModeSettingError;
    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::try_from(value as u8)
    }
}

impl Display for Setting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", *self as u8)
    }
}

impl Escape for Setting {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        write!(w, "{}", *self as u8)
    }
}
