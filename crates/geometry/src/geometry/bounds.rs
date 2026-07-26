use std::fmt::{Debug, Formatter};
use std::marker::Destruct;
use std::ops::{Add, AddAssign, Sub, SubAssign};
use number::{CheckedSub, SaturatingAdd, SaturatingSub, Zero};
use crate::{Edges, Point, Rect, Size};

/// A rectangular region with an origin point and a size.
#[derive(Copy)]
#[derive_const(Default, Clone, Eq, PartialEq)]
pub struct Bounds<T = u16> {
    pub origin: Point<T>,
    pub size: Size<T>,
}

const impl<T: [const] Default> Bounds<T> {
    pub fn empty() -> Self {
        Self {
            origin: Point::default(),
            size: Size::default(),
        }
    }
}
const impl<T> Bounds<T> {
    /// Create a new bound from an origin point and a size.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Bounds, Point};
    /// let bound1 = Bounds::new(Point::new(0, 0), Size::new(10, 10));
    /// let bound2 = Bounds::new(Point::new(0, 0), Size::new(10, 10));
    /// assert_eq!(bound1, bound2);
    /// ```
    pub fn new(origin: Point<T>, size: Size<T>) -> Self {
        Self { origin, size }
    }
}

const impl<T> Bounds<T> where T: [const] CheckedSub + Copy {
    /// Create new bounds from min and max points.
    ///
    /// Returns `None` if the bounds are invalid.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Bounds, Point};
    /// let bounds = Bounds::try_new(Point::new(0, 0), Point::new(10, 10));
    /// assert!(bounds.is_some());
    ///
    /// let bounds = Bounds::try_new(Point::new(10, 10), Point::new(0, 0));
    /// assert!(bounds.is_none());
    /// ```
    pub fn try_rect(min: Point<T>, max: Point<T>) -> Option<Self> {
        let width = max.x.checked_sub(min.x)?;
        let height = max.y.checked_sub(min.y)?;
        Some(Self { origin: min, size: Size::new(width, height) })
    }

    /// Create new bounds from min and max points.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Bounds, Point};
    /// let bounds = Bounds::new(Point::new(0, 0), Size::new(10, 10));
    /// assert_eq!(bounds.size, Size::new(10, 10));
    /// assert_eq!(bounds.origin, Point::new(0, 0));
    /// ```
    pub fn rect(min: Point<T>, max: Point<T>) -> Self {
        Self::try_rect(min, max).expect("Bounds::rect failed: Max must be greater than min")
    }
}

impl Bounds {
    pub fn set_height(&mut self, height: u16) {
        self.size.height = height;
    }
    pub fn set_width(&mut self, width: u16) {
        self.size.width = width;
    }
}

const impl<T: [const] Zero> From<Size<T>> for Bounds<T> {
    fn from(value: Size<T>) -> Self {
        Self::new(Point::ZERO, value)
    }
}

const impl<T: [const] CheckedSub + Copy> From<Rect<T>> for Bounds<T> {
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

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Point<T>> for Bounds<T> {
    type Output = Self;

    fn add(self, rhs: Point<T>) -> Self::Output {
        Self {
            origin: self.origin + rhs,
            size: self.size + rhs,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Point<T>> for Bounds<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Point<T>) {
        self.origin += rhs;
        self.size += rhs;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Point<T>> for Bounds<T> {
    type Output = Self;

    fn sub(self, rhs: Point<T>) -> Self {
        Self {
            origin: self.origin - rhs,
            size: self.size - rhs,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<Point<T>> for Bounds<T> {
    fn sub_assign(&mut self, rhs: Point<T>) {
        self.origin -= rhs;
        self.size -= rhs;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy> SaturatingAdd<Point<T>> for Bounds<T> {
    fn saturating_add(self, rhs: Point<T>) -> Self {
        Self {
            origin: self.origin.saturating_add(rhs),
            size: self.size.saturating_add(rhs),
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy> SaturatingSub<Point<T>> for Bounds<T> {
    fn saturating_sub(self, rhs: Point<T>) -> Self {
        Self {
            origin: self.origin.saturating_sub(rhs),
            size: self.size.saturating_sub(rhs),
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy> Add<Edges<T>> for Bounds<T> {
    type Output = Self;

    fn add(self, rhs: Edges<T>) -> Self::Output {
        let origin_x = self.origin.x - rhs.left;
        let origin_y = self.origin.y - rhs.top;
        let size_w = self.size.width + rhs.right;
        let size_h = self.size.height + rhs.bottom;

        Bounds {
            origin: Point { x: origin_x, y: origin_y },
            size: Size { width: size_w, height: size_h },
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Edges<T>> for Bounds<T> {
    type Output = Self;

    fn sub(self, rhs: Edges<T>) -> Self {
        let origin_x = self.origin.x + rhs.left;
        let origin_y = self.origin.y + rhs.top;
        let size_w = self.size.width - rhs.right;
        let size_h = self.size.height - rhs.bottom;

        Bounds {
            origin: Point { x: origin_x, y: origin_y },
            size: Size { width: size_w, height: size_h },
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
