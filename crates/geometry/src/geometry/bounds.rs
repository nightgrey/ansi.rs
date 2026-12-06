use crate::{Point, Rect, Size};
use number::{CheckedSub, SaturatingAdd, SaturatingSub, Zero};
use std::fmt::{Debug, Formatter};
use std::marker::Destruct;
use std::ops::{Add, AddAssign, Sub, SubAssign};

/// A rectangular region with an origin point and a size.
#[derive(Copy)]
#[derive_const(Default, Clone, Eq, PartialEq)]
pub struct Bounds<T = u16> {
    /// The top-left corner of the region.
    pub origin: Point<T>,
    /// The extent of the region from the origin.
    pub size: Size<T>,
}

const impl<T> Bounds<T> {
    /// Bounds at the default origin with the default (zero) size.
    pub fn empty() -> Self
    where
        T: [const] Default,
    {
        Self {
            origin: Point::default(),
            size: Size::default(),
        }
    }
    /// Create a new bound from an origin point and a size.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Bounds, Point, Size};
    /// let bound1 = Bounds::new(Point::new(0, 0), Size::new(10, 10));
    /// let bound2 = Bounds::new(Point::new(0, 0), Size::new(10, 10));
    /// assert_eq!(bound1, bound2);
    /// ```
    pub fn new(origin: impl [const] Into<Point<T>>, size: impl [const] Into<Size<T>>) -> Self {
        Self {
            origin: origin.into(),
            size: size.into(),
        }
    }
    /// Create new bounds from min and max points.
    ///
    /// Returns `None` if the bounds are invalid.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Bounds, Point};
    /// let bounds = Bounds::try_rect(Point::new(0u16, 0), Point::new(10, 10));
    /// assert!(bounds.is_some());
    ///
    /// // `max < min` only fails where the subtraction can't go negative.
    /// let bounds = Bounds::try_rect(Point::new(10u16, 10), Point::new(0, 0));
    /// assert!(bounds.is_none());
    /// ```
    pub fn try_rect(min: Point<T>, max: Point<T>) -> Option<Self>
    where
        T: [const] CheckedSub<T, Output = T> + Copy,
    {
        let width = max.x.checked_sub(min.x)?;
        let height = max.y.checked_sub(min.y)?;
        Some(Self {
            origin: min,
            size: Size::new(width, height),
        })
    }

    /// Create new bounds from min and max points.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Bounds, Point, Size};
    /// let bounds = Bounds::rect(Point::new(0, 0), Point::new(10, 10));
    /// assert_eq!(bounds.size, Size::new(10, 10));
    /// assert_eq!(bounds.origin, Point::new(0, 0));
    /// ```
    pub fn rect(min: Point<T>, max: Point<T>) -> Self
    where
        T: [const] CheckedSub<T, Output = T> + Copy,
    {
        Self::try_rect(min, max).expect("Bounds::rect failed: Max must be greater than min")
    }
}

const impl<T: [const] Zero> From<Size<T>> for Bounds<T> {
    fn from(value: Size<T>) -> Self {
        Self::new(Point::ZERO, value)
    }
}

const impl<T: [const] CheckedSub<T, Output = T> + Copy> From<Rect<T>> for Bounds<T> {
    fn from(value: Rect<T>) -> Self {
        Self::rect(value.min, value.max)
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Destruct> Add for Bounds<T> {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            origin: self.origin + rhs.origin,
            size: self.size + rhs.size,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct> AddAssign for Bounds<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.origin += rhs.origin;
        self.size += rhs.size;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct> Sub for Bounds<T> {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            origin: self.origin - rhs.origin,
            size: self.size - rhs.size,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct> SubAssign for Bounds<T> {
    fn sub_assign(&mut self, rhs: Self) {
        self.origin -= rhs.origin;
        self.size -= rhs.size;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct> SaturatingAdd for Bounds<T> {
    fn saturating_add(self, rhs: Self) -> Self {
        Self {
            origin: self.origin.saturating_add(rhs.origin),
            size: self.size.saturating_add(rhs.size),
        }
    }
}
const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct> SaturatingSub for Bounds<T> {
    fn saturating_sub(self, rhs: Self) -> Self {
        Self {
            origin: self.origin.saturating_sub(rhs.origin),
            size: self.size.saturating_sub(rhs.size),
        }
    }
}

impl<T: Debug> Debug for Bounds<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Bounds")
            .field(&self.origin)
            .field(&self.size)
            .finish()
    }
}
