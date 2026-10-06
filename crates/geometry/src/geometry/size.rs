use crate::{Bounded, Bounds, Rect};
use number::{Number, SaturatingAdd, SaturatingSub};
use std::fmt::{Debug, Display, Formatter};
use std::marker::Destruct;
use std::ops::{Add, AddAssign, Sub, SubAssign};

/// A 2D size representing width and height.
///
/// Used to represent the dimensions of rectangles, nodes, and other 2D regions.
///
/// # Example
///
/// ```rust
/// use geometry::Size;
///
/// let size = Size::new(80, 24);
/// assert_eq!(size.width, 80);
/// assert_eq!(size.height, 24);
/// ```
#[derive(Copy)]
#[derive_const(Clone, Default, PartialEq, Eq)]
pub struct Size<T = u16> {
    /// Width in columns.
    pub width: T,

    /// Height in rows.
    pub height: T,
}

impl<T> Size<T> {
    /// Create a new size with the given dimensions.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Size;
    /// let size = Size::new(40, 12);
    /// ```
    pub const fn new(width: T, height: T) -> Self {
        Self { width, height }
    }

    /// Create a size with equal width and height.
    pub const fn both(value: T) -> Self
    where
        T: Copy,
    {
        Self::new(value, value)
    }

    pub const fn from<U>(value: Size<U>) -> Self
    where
        U: Copy + [const] Into<T>,
        Self: [const] Destruct,
    {
        Self::new(value.width.into(), value.height.into())
    }

    pub const fn into<U>(self) -> Size<U>
    where
        U: Copy + [const] From<T>,
        Self: [const] Destruct,
    {
        Size::new(U::from(self.width), U::from(self.height))
    }
}
const impl<T: [const] From<U>, U> From<(U, U)> for Size<T>
where
    U: [const] Destruct,
{
    fn from(value: (U, U)) -> Self {
        Self::new(value.0.into(), value.1.into())
    }
}
const impl<T: [const] Default> Size<T> {
    pub fn empty() -> Self {
        Self {
            width: T::default(),
            height: T::default(),
        }
    }
}
const impl<T: [const] Add<T, Output = T> + [const] Destruct> Add for Size<T> {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            width: self.width + rhs.width,
            height: self.height + rhs.height,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct> AddAssign for Size<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.width += rhs.width;
        self.height += rhs.height;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct> Sub for Size<T> {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            width: self.width - rhs.width,
            height: self.height - rhs.height,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct> SubAssign for Size<T> {
    fn sub_assign(&mut self, rhs: Self) {
        self.width -= rhs.width;
        self.height -= rhs.height;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct> SaturatingAdd for Size<T> {
    fn saturating_add(self, rhs: Self) -> Self {
        Self {
            width: self.width.saturating_add(rhs.width),
            height: self.height.saturating_add(rhs.height),
        }
    }
}
const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct> SaturatingSub for Size<T> {
    fn saturating_sub(self, rhs: Self) -> Self {
        Self {
            width: self.width.saturating_sub(rhs.width),
            height: self.height.saturating_sub(rhs.height),
        }
    }
}

const impl<T: [const] Number> From<Rect<T>> for Size<T> {
    fn from(value: Rect<T>) -> Self {
        value.size()
    }
}

const impl<T: [const] Number> From<Bounds<T>> for Size<T> {
    fn from(value: Bounds<T>) -> Self {
        value.size()
    }
}

impl<T: Debug> Debug for Size<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}x{:?}", self.width, self.height)
    }
}

impl<T: Display> Display for Size<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}
