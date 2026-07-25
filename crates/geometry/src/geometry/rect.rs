use crate::{Bounded, Edges, Point, Size, Steps};
use number::{Ops, SaturatingAdd, SaturatingOps, SaturatingSub, Zero};
use std::fmt::{Debug, Formatter};
use std::marker::Destruct;
use std::ops::{Add, AddAssign, Sub, SubAssign};

/// An axis-aligned rectangle for screen-space coordinates.
///
/// Rectangles are represented as half-open ranges: `[min, max)`.
/// The `min` point is inclusive, the `max` point is exclusive.
#[derive(Copy)]
#[derive_const(Default, Clone, Eq, PartialEq)]
pub struct Rect<T = u16> {
    /// Minimum (top-left) point (inclusive).
    pub min: Point<T>,

    /// Maximum (bottom-right) point (exclusive).
    pub max: Point<T>,
}

const impl<T> Rect<T> {
    /// Create a new rectangle from min and max points.
    ///
    /// Accepts anything convertible to [`Point`], including tuples.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Rect, Point};
    /// let rect1 = Rect::bounds(Point::new(0, 0), Point::new(10, 10));
    /// let rect2 = Rect::bounds(Point::new(0, 0), Point::new(10, 10));
    /// assert_eq!(rect1, rect2);
    /// ```
    pub fn bounds(min: Point<T>, max: Point<T>) -> Self {
        Self { min, max }
    }
}

const impl Rect {
    #[must_use]
    pub fn new(x: u16, y: u16, width: u16, height: u16) -> Self {
        Self {
            min: Point::new(x, y),
            max: Point::new(x + width, y + height),
        }
    }

    pub fn set_height(&mut self, height: u16) {
        self.max.y = self.min.y + height;
    }

    pub fn set_width(&mut self, width: u16) {
        self.max.x = self.min.x + width;
    }
}

impl Rect {
    #[must_use]
    pub fn iter(&self) -> Steps<Self> {
        Steps::new(*self)
    }
}

impl<T: Zero> From<Size<T>> for Rect<T> {
    fn from(value: Size<T>) -> Self {
        Self::bounds(Point::ZERO, Point::new(value.width, value.height))
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Destruct> Add for Rect<T> {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            min: self.min + rhs.min,
            max: self.max + rhs.max,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct> AddAssign for Rect<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.min += rhs.min;
        self.max += rhs.max;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct> Sub for Rect<T> {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            min: self.min - rhs.min,
            max: self.max - rhs.max,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct> SubAssign for Rect<T> {
    fn sub_assign(&mut self, rhs: Self) {
        self.min -= rhs.min;
        self.max -= rhs.max;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct> SaturatingAdd for Rect<T> {
    fn saturating_add(self, rhs: Self) -> Self {
        Self {
            min: self.min.saturating_add(rhs.min),
            max: self.max.saturating_add(rhs.max),
        }
    }
}
const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct> SaturatingSub for Rect<T> {
    fn saturating_sub(self, rhs: Self) -> Self {
        Self {
            min: self.min.saturating_sub(rhs.min),
            max: self.max.saturating_sub(rhs.max),
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Point<T>> for Rect<T> {
    type Output = Self;

    fn add(self, rhs: Point<T>) -> Self::Output {
        Self {
            min: self.min + rhs,
            max: self.max + rhs,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Point<T>> for Rect<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Point<T>) {
        self.min += rhs;
        self.max += rhs;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Point<T>> for Rect<T> {
    type Output = Self;

    fn sub(self, rhs: Point<T>) -> Self {
        Self {
            min: self.min - rhs,
            max: self.max - rhs,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<Point<T>> for Rect<T> {
    fn sub_assign(&mut self, rhs: Point<T>) {
        self.min -= rhs;
        self.max -= rhs;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy> SaturatingAdd<Point<T>> for Rect<T> {
    fn saturating_add(self, rhs: Point<T>) -> Self {
        Self {
            min: self.min.saturating_add(rhs),
            max: self.max.saturating_add(rhs),
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy> SaturatingSub<Point<T>> for Rect<T> {
    fn saturating_sub(self, rhs: Point<T>) -> Self {
        Self {
            min: self.min.saturating_sub(rhs),
            max: self.max.saturating_sub(rhs),
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy> Add<Edges<T>> for Rect<T> {
    type Output = Self;

    fn add(self, rhs: Edges<T>) -> Self::Output {
        let min_x = self.min.x - rhs.left;
        let min_y = self.min.y - rhs.top;
        let max_x = self.max.x + rhs.right;
        let max_y = self.max.y + rhs.bottom;

        Rect {
            min: Point { x: min_x, y: min_y },
            max: Point { x: max_x, y: max_y },
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Edges<T>> for Rect<T> {
    type Output = Self;

    fn sub(self, rhs: Edges<T>) -> Self {
        let min_x = self.min.x + rhs.left;
        let min_y = self.min.y + rhs.top;
        let max_x = self.max.x - rhs.right;
        let max_y = self.max.y - rhs.bottom;

        Rect {
            min: Point { x: min_x, y: min_y },
            max: Point { x: max_x, y: max_y },
        }
    }
}

impl<T: Debug> Debug for Rect<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Rect")
            .field(&self.min)
            .field(&self.max)
            .finish()
    }
}
