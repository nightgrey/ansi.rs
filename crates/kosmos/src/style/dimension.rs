use std::fmt::{Debug, Display, Formatter};
use std::marker::Destruct;
use number::{Float, Max, Min, Number, One, TryFromAny, TryIntoNumber, Zero};
use super::Space;

/// Dimension
///
/// A defined length: Auto, a definite number or a relative percentage.
#[derive(Copy, Default)]
#[derive_const(Clone, PartialEq)]
pub enum Dimension<T = u16> {
    #[default]
    Auto,
    Value(T),
    Percent(f32),
}

const impl<T> Dimension<T> {
    #[inline]
    pub fn is_auto(self) -> bool where Self: [const] Destruct {
        matches!(self, Self::Auto)
    }

    /// Whether resolving this against `basis` needs a measurement.
    ///
    /// `Auto` is content-shaped by definition; a percentage of an
    /// **indefinite** basis has no arithmetic answer and falls back to auto,
    /// exactly as taffy does. That fallback is what makes the stock
    /// `Percent(1.0)` root shrink-wrap in inline mode with zero configuration.
    pub fn is_resolveable(self, space: Space) -> bool where Self: [const] Destruct {
        match self {
            Self::Auto => true,
            Self::Percent(_) => !space.is_definite(),
            Self::Value(_) => false,
        }
    }

    /// Resolves authored intent into a concrete value.
    ///
    /// - `Value(n)` → `n`
    /// - `Percent(p)` → `basis * p`
    /// - `Auto` → `None`
    pub fn resolve(self, space: Space<T>) -> Option<T> where
        T: [const] Number
    {
        match self {
            Self::Value(value) => match space {
                Space::Value(_) => Some(value),
                _ => None,
            },
            Self::Percent(fraction) => match space {
                Space::Value(basis) => T::try_from_any((f32::from_any(basis) * fraction).round()),
                _ => None,
            },
            Self::Auto => match space {
                Space::Value(_) => None,
                _ => Some(T::ZERO),
            },
        }
    }
}

const impl<T: [const] Zero> Zero for Dimension<T> {
    const ZERO: Self = Self::Value(T::ZERO);
}

const impl<T: [const] One> One for Dimension<T> {
    const ONE: Self = Self::Value(T::ONE);
}
const impl<T: [const] Max> Max for Dimension<T> {
    const MAX: Self = Self::Percent(1.0);
}

const impl<T: [const] Min> Min for Dimension<T> {
    const MIN: Self = Self::Auto;
}
const impl<T> From<T> for Dimension<T> {
    fn from(value: T) -> Self {
        Self::Value(value)
    }
}
const impl From<f32> for Dimension {
    fn from(value: f32) -> Self {
        Self::Percent(value)
    }
}

impl<T: Display> Display for Dimension<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Dimension::Value(n) => write!(f, "{}", *n),
            Dimension::Percent(n) => write!(f, "{:?}%", *n * 100.0),
            Dimension::Auto => write!(f, "Auto")
        }
    }
}
impl<T: Debug> Debug for Dimension<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Dimension::Value(n) => write!(f, "{:?}", *n),
            Dimension::Percent(n) => write!(f, "{:?}%", *n * 100.0),
            Dimension::Auto => write!(f, "Auto")
        }
    }
}