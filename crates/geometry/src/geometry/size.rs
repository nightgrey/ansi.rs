use std::fmt::{Debug, Display, Formatter};
use std::marker::Destruct;
use crate::{Bounded, Bounds, Edges, Point, Rect};
use std::ops::{Add, AddAssign, Div, DivAssign, Sub, SubAssign};
use number::{SaturatingAdd, SaturatingSub};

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
const impl<T: [const] Default> Size<T> {
    pub fn empty() -> Self {
        Self {
            width: T::default(),
            height: T::default(),
        }
    }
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
    
    
    pub fn into<U>(self) -> Size<U>
    where
        U: From<T>,
    {
        Size {
            width: self.width.into(),
            height: self.height.into(),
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

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Point<T>> for Size<T> {
    type Output = Self;

    fn add(self, rhs: Point<T>) -> Self::Output {
        Self {
            width: self.width + rhs.x,
            height: self.height + rhs.y,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Point<T>> for Size<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Point<T>) {
        self.width += rhs.x;
        self.height += rhs.y;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Point<T>> for Size<T> {
    type Output = Self;

    fn sub(self, rhs: Point<T>) -> Self {
        Self {
            width: self.width - rhs.x,
            height: self.height - rhs.y,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<Point<T>> for Size<T> {
    fn sub_assign(&mut self, rhs: Point<T>) {
        self.width -= rhs.x;
        self.height -= rhs.y;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy> SaturatingAdd<Point<T>> for Size<T> {
    fn saturating_add(self, rhs: Point<T>) -> Self {
        Self {
            width: self.width.saturating_add(rhs.x),
            height: self.height.saturating_add(rhs.y),
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy> SaturatingSub<Point<T>> for Size<T> {
    fn saturating_sub(self, rhs: Point<T>) -> Self {
        Self {
            width: self.width.saturating_sub(rhs.x),
            height: self.height.saturating_sub(rhs.y),
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Edges<T>> for Size<T> {
    type Output = Self;

    fn add(self, rhs: Edges<T>) -> Self::Output {
        let width = self.width + rhs.left + rhs.right;
        let height = self.height + rhs.top + rhs.bottom;

        Size {
            width,
            height,
        }
    }
}

const impl<T: [const] Sub<T, Output = T> +[const] Destruct + Copy> Sub<Edges<T>> for Size<T> {
    type Output = Self;

    fn sub(self, rhs: Edges<T>) -> Self {
        let width = self.width - rhs.left - rhs.right;
        let height = self.height - rhs.top - rhs.bottom;

        Size {
            width,
            height,
        }
    }
}

// Size + T

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<T> for Size<T> {
    type Output = Self;

    fn add(self, rhs: T) -> Self::Output {
        Self {
            width: self.width + rhs,
            height: self.height + rhs,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<T> for Size<T> {
    #[inline]
    fn add_assign(&mut self, rhs: T) {
        self.width += rhs;
        self.height += rhs;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<T> for Size<T> {
    type Output = Self;

    fn sub(self, rhs: T) -> Self {
        Self {
            width: self.width - rhs,
            height: self.height - rhs,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<T> for Size<T> {
    fn sub_assign(&mut self, rhs: T) {
        self.width -= rhs;
        self.height -= rhs;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy> SaturatingAdd<T> for Size<T> {
    fn saturating_add(self, rhs: T) -> Self {
        Self {
            width: self.width.saturating_add(rhs),
            height: self.height.saturating_add(rhs),
        }
    }
}
const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy> SaturatingSub<T> for Size<T> {
    fn saturating_sub(self, rhs: T) -> Self {
        Self {
            width: self.width.saturating_sub(rhs),
            height: self.height.saturating_sub(rhs),
        }
    }
}

const impl From<Rect> for Size {
    fn from(value: Rect) -> Self {
        Self::new(value.width(), value.height())
    }
}

const impl From<Bounds> for Size {
    fn from(value: Bounds) -> Self {
        value.size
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