//! A global override for color output.
use crate::ColorSpace;
use core::sync::atomic::{AtomicUsize, Ordering};
use derive_more::{Deref, DerefMut};

/// Selection for overriding color output
#[allow(clippy::exhaustive_enums)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ColorProfile {
    /// Detect the profile from the environment.
    #[default]
    Auto,
    /// Pass colors through without conversion.
    Transparent,
    /// Convert all colors to this color space.
    Convert(ColorSpace),
    /// Use at least this color space.
    Minimum(ColorSpace),
    /// Cap color output at this color space.
    Maximum(ColorSpace),
    /// Disable color output entirely.
    None,
}

impl ColorProfile {
    /// The currently active global [`ColorProfile`].
    pub fn global() -> Self {
        COLOR_PROFILE.get()
    }

    /// Overrides the detected [`ColorProfile`] globally.
    pub fn set(self) {
        COLOR_PROFILE.set(self);
    }
}

const impl From<ColorProfile> for usize {
    fn from(value: ColorProfile) -> Self {
        match value {
            ColorProfile::Auto => 0,
            ColorProfile::Transparent => 1,
            ColorProfile::Convert(color_space) => 10 + usize::from(color_space),
            ColorProfile::Minimum(color_space) => 20 + usize::from(color_space),
            ColorProfile::Maximum(color_space) => 30 + usize::from(color_space),
            ColorProfile::None => 40,
        }
    }
}
impl From<usize> for ColorProfile {
    fn from(value: usize) -> Self {
        match value {
            0 => ColorProfile::Auto,
            1 => ColorProfile::Transparent,
            10..20 => ColorProfile::Convert(ColorSpace::from(value - 10)),
            20..30 => ColorProfile::Minimum(ColorSpace::from(value - 20)),
            30..40 => ColorProfile::Maximum(ColorSpace::from(value - 30)),
            40 => ColorProfile::None,
            _ => ColorProfile::Auto,
        }
    }
}

static COLOR_PROFILE: GlobalColorProfile = GlobalColorProfile::new();

/// A thread-safe cell holding the currently active profile.
#[derive(Debug, Deref, DerefMut)]
pub(crate) struct GlobalColorProfile(AtomicUsize);

impl GlobalColorProfile {
    pub(crate) const fn new() -> Self {
        Self(AtomicUsize::new(ColorProfile::Auto.into()))
    }

    pub(crate) fn get(&self) -> ColorProfile {
        self.0.load(Ordering::SeqCst).into()
    }

    pub(crate) fn set(&self, choice: impl Into<usize>) {
        self.0.store(choice.into(), Ordering::SeqCst);
    }
}

impl Default for GlobalColorProfile {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn choice_serialization() {
        let expected = vec![
            ColorProfile::Auto,
            ColorProfile::Transparent,
            ColorProfile::Convert(ColorSpace::Base),
            ColorProfile::Minimum(ColorSpace::Base),
            ColorProfile::Maximum(ColorSpace::Base),
            ColorProfile::None,
        ];
        let values: Vec<usize> = expected.iter().copied().map(ColorProfile::into).collect();
        let actual: Vec<_> = values.iter().cloned().map(ColorProfile::from).collect();
        assert_eq!(expected, actual);
    }
}
