use crate::{Align, Alignment, Bounded, Bounds, OrdBy, Point, Size};
use number::{CheckedAdd, Number, SaturatingAdd, SaturatingSub, Zero};
use std::fmt::{Debug, Formatter, from_fn};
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

const impl<T: Copy> Rect<T> {
    /// Tries to create a new rectangle from its x, y, width, and height.
    ///
    /// Returns `None` on overflow, or if width or height are negative.
    pub fn try_new(x: T, y: T, width: T, height: T) -> Option<Self>
    where
        T: [const] CheckedAdd<T, Output = T> + [const] PartialOrd,
    {
        let min = Point::new(x, y);
        let max = Point::new(x.checked_add(width)?, y.checked_add(height)?);
        Rect::try_min_max(min, max)
    }

    /// Create a new rectangle from its x, y, width, and height.
    ///
    /// Saturates on overflow.
    #[inline]
    #[must_use]
    pub fn new(x: T, y: T, width: T, height: T) -> Self
    where
        Point<T>: [const] OrdBy,
        T: [const] SaturatingAdd<T, Output = T>,
    {
        Self::min_max(
            Point::new(x, y),
            Point::new(x.saturating_add(width), y.saturating_add(height)),
        )
    }

    /// Create a new rectangle from min and max points.
    ///
    /// Returns `None` if the rectangle would be invalid (i.e. empty or inverted / `min >= max`).
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Rect, Point};
    /// let valid = Rect::try_min_max(Point::new(0, 0), Point::new(10, 10));
    /// assert!(valid.is_some());
    ///
    /// let invalid = Rect::try_min_max(Point::new(10, 10), Point::new(0, 0));
    /// assert!(invalid.is_none());
    /// ```
    pub fn try_min_max(min: Point<T>, max: Point<T>) -> Option<Self>
    where
        T: [const] PartialOrd,
    {
        if min.x <= max.x && min.y <= max.y {
            Some(Self { min, max })
        } else {
            None
        }
    }

    /// Create a new rectangle from min and max points, or return the given value if invalid.
    pub fn try_min_max_or(min: Point<T>, max: Point<T>, default: Self) -> Self
    where
        T: [const] PartialOrd + [const] Destruct,
    {
        Self::try_min_max(min, max).unwrap_or(default)
    }

    /// Create a new rectangle from min and max points.
    ///
    /// Normalizes the points so that `min` is always less than `max`.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Rect, Point};
    /// let rect = Rect::min_max(Point::new(0, 0), Point::new(10, 10));
    /// assert_eq!(rect.min, Point::new(0, 0));
    /// assert_eq!(rect.max, Point::new(10, 10));
    /// ```
    pub fn min_max(min: impl [const] Into<Point<T>>, max: impl [const] Into<Point<T>>) -> Self
    where
        Point<T>: [const] OrdBy,
    {
        let min = min.into();
        let max = max.into();
        Self {
            min: min.component_min(max),
            max: min.component_max(max),
        }
    }
}

const impl<T: [const] Default> Rect<T> {
    pub fn empty() -> Self {
        Self {
            min: Point::default(),
            max: Point::default(),
        }
    }
}

const impl<
    T: [const] Number + [const] SaturatingAdd<T, Output = T> + [const] SaturatingSub<T, Output = T>,
> Rect<T>
where
    Point<T>: [const] OrdBy,
{
    /// Places this rect within the given container rect at the given alignment.
    ///
    /// The size of the rect is preserved; only its position changes.
    /// If the rect is larger than the container on some axis, the position is
    /// clamped (saturating) to the nearest edge of the container.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Align, Alignment, Rect};
    /// let container = Rect::new(0, 0, 500, 500);
    /// let inner = Rect::new(0, 0, 10, 10);
    ///
    /// assert_eq!(inner.place_in(&container, Alignment::BottomRight), Rect::new(490, 490, 10, 10));
    /// ```
    #[inline]
    #[must_use]
    pub fn place_in(self, other: &Self, alignment: Alignment) -> Self {
        let width = self.width();
        let height = self.height();

        let x = match alignment.horizontal {
            Align::Start => other.min.x,
            Align::Center => {
                other.min.x + (other.width().saturating_sub(width)) / (T::ONE + T::ONE)
            }
            Align::End => other.max.x.saturating_sub(width),
        };

        let y = match alignment.vertical {
            Align::Start => other.min.y,
            Align::Center => {
                other.min.y + (other.height().saturating_sub(height)) / (T::ONE + T::ONE)
            }
            Align::End => other.max.y.saturating_sub(height),
        };

        // If this rect is larger than the container on an axis, the offset can
        // go below the container's origin (for signed types); clamp it.
        let x = if x < other.min.x { other.min.x } else { x };
        let y = if y < other.min.y { other.min.y } else { y };

        Self::new(x, y, width, height)
    }

    /// Places this rect at the center of the given container rect.
    ///
    /// Shorthand for `placed_in(container, Alignment::Center)`.
    #[inline]
    #[must_use]
    pub fn center_in(self, other: &Self) -> Self {
        self.place_in(other, Alignment::Center)
    }

    /// Places the given rect within `self` at the given alignment, using [`Rect::place_in`].
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Align, Alignment, Rect};
    /// let container = Rect::new(0, 0, 500, 500);
    /// let inner = Rect::new(0, 0, 10, 10);
    ///
    /// assert_eq!(container.place(&inner, Alignment::BottomRight), Rect::new(490, 490, 10, 10));
    /// ```
    pub fn place(&self, other: &Self, alignment: Alignment) -> Self {
        other.place_in(self, alignment)
    }

    /// Places the given rect at the center of `self`.
    #[inline]
    #[must_use]
    pub fn center(&self, other: &Self) -> Self {
        other.place_in(self, Alignment::Center)
    }
}

const impl<T: Zero + Copy> From<Size<T>> for Rect<T>
where
    Point<T>: [const] OrdBy,
{
    fn from(value: Size<T>) -> Self {
        Self::min_max(Point::ZERO, Point::new(value.width, value.height))
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + Copy> From<Bounds<T>> for Rect<T>
where
    Point<T>: [const] OrdBy,
{
    fn from(value: Bounds<T>) -> Self {
        Self::new(
            value.origin.x,
            value.origin.y,
            value.size.width,
            value.size.height,
        )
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

impl<T: Number> Debug for Rect<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Rect")
            .field(&from_fn(|f2| write!(f2, "{:?}..{:?}", self.min, self.max)))
            .field(&self.size())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Alignment;

    #[test]
    fn placed_in_all_alignments() {
        let container = Rect::new(0, 0, 500, 500);
        let inner = Rect::new(0, 0, 10, 10);

        assert_eq!(
            inner.place_in(&container, Alignment::TopLeft),
            Rect::new(0, 0, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::Top),
            Rect::new(245, 0, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::TopRight),
            Rect::new(490, 0, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::Left),
            Rect::new(0, 245, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::Center),
            Rect::new(245, 245, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::Right),
            Rect::new(490, 245, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::BottomLeft),
            Rect::new(0, 490, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::Bottom),
            Rect::new(245, 490, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::BottomRight),
            Rect::new(490, 490, 10, 10)
        );
    }

    #[test]
    fn placed_in_is_relative_to_the_container_origin() {
        let container = Rect::new(100, 200, 50, 30);
        let inner = Rect::new(7, 7, 12, 4);

        assert_eq!(
            inner.place_in(&container, Alignment::TopLeft),
            Rect::new(100, 200, 12, 4)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::Center),
            Rect::new(119, 213, 12, 4)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::BottomRight),
            Rect::new(138, 226, 12, 4)
        );
    }

    #[test]
    fn placed_in_saturates_when_inner_is_larger_than_container() {
        let container = Rect::new(0, 0, 5, 5);
        let inner = Rect::new(0, 0, 10, 10);

        assert_eq!(
            inner.place_in(&container, Alignment::Center),
            Rect::new(0, 0, 10, 10)
        );
        assert_eq!(
            inner.place_in(&container, Alignment::BottomRight),
            Rect::new(0, 0, 10, 10)
        );
    }

    #[test]
    fn centered_in_matches_center_alignment() {
        let container = Rect::new(0, 0, 41, 23);
        let inner = Rect::new(0, 0, 3, 1);

        assert_eq!(
            inner.center_in(&container),
            inner.place_in(&container, Alignment::Center)
        );
        assert_eq!(inner.center_in(&container), Rect::new(19, 11, 3, 1));
    }
}
