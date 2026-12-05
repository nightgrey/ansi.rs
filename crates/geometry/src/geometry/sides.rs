use crate::Size;
use std::marker::Destruct;

/// A dimension along each axis, as produced by
/// [`split`](crate::Split::split): the horizontal and vertical extents of a
/// geometry, regardless of which axis a particular stack treats as its main
/// axis.
#[derive(Copy, Debug)]
#[derive_const(Clone, Default, PartialEq, Eq)]
pub struct Sides<T = u16> {
    /// The horizontal extent, in the unit of `T`.
    pub horizontal: T,
    /// The vertical extent, in the unit of `T`.
    pub vertical: T,
}

const impl<T> Sides<T> {
    /// Create sides with the given horizontal and vertical extents.
    pub fn new(horizontal: T, vertical: T) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }
}

const impl<T: Copy> Sides<T> {
    /// Create sides with equal horizontal and vertical extents.
    pub fn both(value: T) -> Self {
        Self {
            horizontal: value,
            vertical: value,
        }
    }

    /// Swap the horizontal and vertical extents.
    pub fn transpose(self) -> Self {
        Self {
            horizontal: self.vertical,
            vertical: self.horizontal,
        }
    }
}

const impl<T: [const] From<U>, U: [const] Destruct> From<Size<U>> for Sides<T> {
    fn from(value: Size<U>) -> Self {
        Self::new(value.width.into(), value.height.into())
    }
}

const impl<T: [const] From<U>, U: [const] Destruct> From<(U, U)> for Sides<T> {
    fn from(value: (U, U)) -> Self {
        Self::new(value.0.into(), value.1.into())
    }
}
