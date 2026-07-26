use crate::{Bounded, Bounds, Compare, Edges, Point, Size, Steps};
use number::{CheckedAdd, Number, Ops, SaturatingAdd, SaturatingOps, SaturatingSub, Zero};
use std::fmt::{from_fn, Debug, Formatter};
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
const impl<T: [const] Default> Rect<T> {
    pub fn empty() -> Self {
        Self { 
            min: Point::default(),
            max: Point::default(),
        }
    }
}
const impl<T: Copy> Rect<T> {
    /// Create a new rectangle from min and max points.
    ///
    /// Returns `None` if the rectangle is invalid.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Rect, Point};
    /// let rect = Rect::try_new(Point::new(0, 0), Point::new(10, 10));
    /// assert!(rect.is_some());
    ///
    /// let rect = Rect::try_new(Point::new(10, 10), Point::new(0, 0));
    /// assert!(rect.is_none());
    /// ```
    pub fn try_new(min: Point<T>, max: Point<T>) -> Option<Self> where T: [const] PartialOrd {
        if min.x <= max.x && min.y <= max.y {
            Some(Self { min, max })
        } else {
            None
        }

    }

}
const impl<T: Copy> Rect<T> where Point<T>: [const] Compare<T> {

    /// Create a new rectangle from min and max points.
    ///
    /// Normalizes the points so that `min` is always less than `max`.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Rect, Point};
    /// let rect = Rect::new(Point::new(0, 0), Point::new(10, 10));
    /// assert_eq!(rect.min, Point::new(0, 0));
    /// assert_eq!(rect.max, Point::new(10, 10));
    /// ```
    pub fn new(min: impl [const] Into<Point<T>>, max: impl [const] Into<Point<T>>) -> Self {
        let min = min.into();
        let max = max.into();
        Self {
            min: min.min(max),
            max: min.max(max),
        }
    }

    /// Tries to create a new rectangle from its x, y, width, and height.
    ///
    /// Returns `None` on overflow, or if width or height are negative.
    pub fn try_bounds(x: T, y: T, width: T, height: T) -> Option<Self> where T: [const] CheckedAdd + [const] PartialOrd {
        let min = Point::new(x, y);
        let max = Point::new(x.checked_add(width)?, y.checked_add(height)?);
        Rect::try_new(min, max)
    }

    /// Create a new rectangle from its x, y, width, and height.
    ///
    /// Saturates on overflow.
    #[inline]
    #[must_use]
    pub fn bounds(x: T, y: T, width: T, height: T) -> Self where T: [const] SaturatingAdd<T, Output = T> {
        Self::new(
            Point::new(x, y),
            Point::new(x.saturating_add(width), y.saturating_add(height)),
        )
    }
}
const impl<T: [const] Add<T, Output = T> + Copy> Rect<T> {
    pub fn set_height(&mut self, height: T) {
        self.max.y = self.min.y + height;
    }
    pub fn set_width(&mut self, width: T) {
        self.max.x = self.min.x + width;
    }
}

const impl<T: Zero + Copy> From<Size<T>> for Rect<T> where Point<T>: [const] Compare<T> {
    fn from(value: Size<T>) -> Self {
        Self::new(Point::ZERO, Point::new(value.width, value.height))
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + Copy> From<Bounds<T>> for Rect<T> where Point<T>: [const] Compare<T> {
    fn from(value: Bounds<T>) -> Self {
        Self::bounds(value.origin.x, value.origin.y, value.size.width, value.size.height)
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

impl<T: Number> Debug for Rect<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Rect")
            .field(&from_fn(|f2| {
                write!(f2, "{:?}..{:?}", self.min, self.max)
            }))
            .field(&self.size())
            .finish()
    }
}
