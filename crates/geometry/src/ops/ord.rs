use crate::{Bounds, Point, Rect, Size};
use std::marker::Destruct;

/// Trait for ordering by component-wise comparison.
pub const trait OrdBy<T> {
    /// Returns the smaller value by component-wise comparison.
    ///
    /// # Example
    ///
    /// ```
    /// # use geometry::{Point, OrdBy};
    ///
    /// // Component-wise minimum
    /// let result = Point::new(1, 2).min_component(Point::new(3, 0));
    /// assert_eq!(result.x, 1);
    /// assert_eq!(result.y, 0);
    /// ```
    fn min_component(self, other: Self) -> Self;
    /// Returns the larger value by component-wise comparison.
    ///
    /// # Example
    ///
    /// ```
    /// # use geometry::{Point, OrdBy};
    ///
    /// let result = Point::new(1, 2).max_component(Point::new(3, 0));
    /// assert_eq!(result.x, 3);
    /// assert_eq!(result.y, 2);
    /// ```
    fn max_component(self, other: Self) -> Self;
    /// Returns the value clamped to the given range by component-wise comparison.
    ///
    /// Shortcut for `self.max_by(min).min_by(max)`.
    ///
    /// # Example
    ///
    /// ```
    /// # use geometry::{Point, OrdBy};
    /// let result = Point::new(7, 50).clamp(Point::new(5, 5), Point::new(10, 10));
    /// assert_eq!(result.x, 7);
    /// assert_eq!(result.y, 10);
    /// ```
    fn clamp(self, min: Self, max: Self) -> Self
    where
        Self: Sized,
    {
        self.max_component(min).min_component(max)
    }
}

const impl<T: [const] Ord + [const] Destruct> OrdBy<T> for Point<T> {
    fn min_component(self, other: Self) -> Self {
        Point {
            x: Ord::min(self.x, other.x),
            y: Ord::min(self.y, other.y),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Point {
            x: Ord::max(self.x, other.x),
            y: Ord::max(self.y, other.y),
        }
    }
}

const impl<T: [const] Ord + [const] Destruct> OrdBy<T> for Size<T> {
    fn min_component(self, other: Self) -> Self {
        Size {
            width: Ord::min(self.width, other.width),
            height: Ord::min(self.height, other.height),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Size {
            width: Ord::max(self.width, other.width),
            height: Ord::max(self.height, other.height),
        }
    }
}

const impl<T: [const] Ord + [const] Destruct> OrdBy<T> for Rect<T> {
    fn min_component(self, other: Self) -> Self {
        Rect {
            min: OrdBy::min_component(self.min, other.min),
            max: OrdBy::min_component(self.max, other.max),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Rect {
            min: OrdBy::max_component(self.min, other.min),
            max: OrdBy::max_component(self.max, other.max),
        }
    }
}

const impl<T: [const] Ord + [const] Destruct> OrdBy<T> for Bounds<T> {
    fn min_component(self, other: Self) -> Self {
        Bounds {
            origin: OrdBy::min_component(self.origin, other.origin),
            size: OrdBy::min_component(self.size, other.size),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Bounds {
            origin: OrdBy::max_component(self.origin, other.origin),
            size: OrdBy::max_component(self.size, other.size),
        }
    }
}
