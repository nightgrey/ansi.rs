use std::marker::Destruct;
use number::{Max, Min, One, Zero};
use crate::style::dimension::Dimension;

#[derive(Copy, Debug, Clone, PartialEq, Eq, Default)]
pub enum Space<T = u16> {
    /// The amount of space available is a definite number.
    Value(T),
    #[default]
    /// The amount of space available is indefinite and the node should be laid out under a min-content constraint
    Min,
    /// The amount of space available is indefinite and the node should be laid out under a max-content constraint
    Max,
}

impl<T> Space<T> {
    pub const fn new(value: impl [const] Into<T> + Copy) -> Self {
        Self::Value(value.into())
    }

    /// Whether this axis carries a number. The indefinite variants are what
    /// make a percentage fall back to auto — see [`Dimension::is_resolveable`].
    #[inline]
    #[must_use]
    pub const fn is_definite(&self) -> bool where Self: [const] Destruct {
        matches!(self, Self::Value(_))
    }

    /// The definite number, or `None`.
    #[inline]
    #[must_use]
    pub const fn value(self) -> Option<T> where Self: [const] Destruct {
        match self {
            Self::Value(value) => Some(value),
            Self::Min | Self::Max => None,
        }
    }
}
const impl<T: [const] Zero> Zero for Space<T> {
    const ZERO: Self = Self::Value(T::ZERO);
}

const impl<T: [const] One> One for Space<T> {
    const ONE: Self = Self::Value(T::ONE);
}
const impl<T: [const] Max> Max for Space<T> {
    const MAX: Self = Self::Max;
}

const impl<T: [const] Min> Min for Space<T> {
    const MIN: Self = Self::Min;
}

const impl<T> From<T> for Space<T> {
    fn from(value: T) -> Self {
        Self::Value(value)
    }
}

const impl<T> From<Space<T>> for Dimension<T> where T: [const] Destruct {
    fn from(value: Space<T>) -> Self {
        match value {
            Space::Value(value) => Dimension::Value(value),
            Space::Min => Dimension::Auto,
            Space::Max => Dimension::Auto,
        }
    }
}