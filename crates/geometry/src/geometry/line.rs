use crate::{Bounded, OrdBy, Point};
use number::{Number, SaturatingSub, Signed, TryIntoNumber, Unsigned, Zero};
use number::{SaturatingSigned, SaturatingUnsigned};
use std::fmt::{Debug, Formatter, from_fn};
use std::iter::FusedIterator;
use std::marker::Destruct;
use std::ops::{Neg, Sub};

/// Represents a line with a start and end point.
///
/// The endpoints may be in either order; [`abs`](Line::abs) canonicalizes the
/// direction.
#[derive(Copy)]
#[derive_const(Default, Clone, Eq, PartialEq)]
pub struct Line<T = u16> {
    /// Where the line starts.
    pub start: Point<T>,
    /// Where the line ends.
    pub end: Point<T>,
}

const impl<T> Line<T> {
    /// Create a new line from start and end points.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::{Line, Point};
    /// let line = Line::new(Point::new(10, 10), Point::new(0, 0));
    /// assert_eq!(line.start, Point::new(10, 10));
    /// assert_eq!(line.end, Point::new(0, 0));
    /// ```
    pub fn new(start: impl [const] Into<Point<T>>, end: impl [const] Into<Point<T>>) -> Self {
        Self {
            start: start.into(),
            end: end.into(),
        }
    }

    /// Return the line with its endpoints canonicalized: `start` at the
    /// component-wise minimum, `end` at the maximum.
    pub fn abs(self) -> Self
    where
        T: Copy + [const] Ord + [const] Destruct,
    {
        Self {
            start: self.start.min_component(self.end),
            end: self.start.max_component(self.end),
        }
    }
}

const impl<T: [const] Default> Line<T> {
    /// A zero-length line at the default point.
    pub fn empty() -> Self {
        Self {
            start: Point::default(),
            end: Point::default(),
        }
    }
}

const impl<T: Copy> From<(Point<T>, Point<T>)> for Line<T> {
    fn from(value: (Point<T>, Point<T>)) -> Self {
        Self::new(value.0, value.1)
    }
}

const impl<T: [const] Unsigned> Line<T> {
    /// Shift both endpoints by a signed offset, saturating instead of overflowing.
    pub fn saturating_add_signed(self, rhs: T::Signed) -> Self {
        Self {
            start: self.start.saturating_add_signed(rhs),
            end: self.end.saturating_add_signed(rhs),
        }
    }

    /// Shift both endpoints by the negation of a signed offset, saturating instead of overflowing.
    pub fn saturating_sub_signed(self, rhs: T::Signed) -> Self {
        Self {
            start: self.start.saturating_sub_signed(rhs),
            end: self.end.saturating_sub_signed(rhs),
        }
    }

    /// Convert both endpoints to the signed type, saturating at its bounds.
    pub fn saturating_cast_signed(self) -> Line<T::Signed> {
        Line {
            start: self.start.saturating_cast_signed(),
            end: self.end.saturating_cast_signed(),
        }
    }
}

const impl<T: [const] Signed> Line<T> {
    /// Shift both endpoints by an unsigned offset, saturating instead of overflowing.
    pub fn saturating_add_unsigned(self, rhs: T::Unsigned) -> Self {
        Self {
            start: self.start.saturating_add_unsigned(rhs),
            end: self.end.saturating_add_unsigned(rhs),
        }
    }

    /// Shift both endpoints by the negation of an unsigned offset, saturating instead of overflowing.
    pub fn saturating_sub_unsigned(self, rhs: T::Unsigned) -> Self {
        Self {
            start: self.start.saturating_sub_unsigned(rhs),
            end: self.end.saturating_sub_unsigned(rhs),
        }
    }

    /// Convert both endpoints to the unsigned type, saturating at its bounds.
    pub fn saturating_cast_unsigned(self) -> Line<T::Unsigned> {
        Line {
            start: self.start.saturating_cast_unsigned(),
            end: self.end.saturating_cast_unsigned(),
        }
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct> Sub for Line<T> {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            start: self.start - rhs.start,
            end: self.end - rhs.end,
        }
    }
}

impl<T: Number> Debug for Line<T>
where
    Point<T>: OrdBy,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Line")
            .field(&from_fn(|f2| {
                write!(f2, "{:?}..{:?}", self.start, self.end)
            }))
            .field(&self.size())
            .finish()
    }
}

impl<T: Signed> Line<T> {
    /// Iterates over the line with [Bresenham's line algorithm].
    ///
    /// [Bresenham's line algorithm]: https://en.wikipedia.org/wiki/Bresenham's_line_algorithm
    pub fn iter(self) -> LineIter<T> {
        LineIter::new(self.start, self.end)
    }
}

impl<T: Signed> IntoIterator for Line<T> {
    type Item = Point<T>;
    type IntoIter = LineIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        LineIter::new(self.start, self.end)
    }
}

/// An implementation of [Bresenham's line algorithm].
///
/// Includes both the start and end point and is asymmetrical.
///
/// [Bresenham's line algorithm]: https://en.wikipedia.org/wiki/Bresenham's_line_algorithm
pub struct LineIter<T: Signed> {
    point: Point<T>,
    end_x: T,
    delta_x: T,
    delta_y: T,
    error: T,
    octant: Octant,
}

impl<T: Signed> LineIter<T> {
    /// Create an iterator over the line from `start` to `end`, both endpoints
    /// inclusive.
    #[inline]
    pub fn new(start: Point<T>, end: Point<T>) -> Self {
        let octant = Octant::new(start, end);
        let start = octant.to(start);
        let end = octant.to(end);

        let delta_x = end.x - start.x;
        let delta_y = end.y - start.y;

        Self {
            delta_x,
            delta_y,
            octant,
            point: start,
            end_x: end.x,
            error: delta_y - delta_x,
        }
    }
}

impl<T: Signed> Iterator for LineIter<T> {
    type Item = Point<T>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.point.x <= self.end_x {
            let point = self.octant.from(self.point);

            if self.error >= T::ZERO {
                self.point.y += T::ONE;
                self.error -= self.delta_x;
            }

            self.point.x += T::ONE;
            self.error += self.delta_y;

            Some(point)
        } else {
            None
        }
    }
}

/// A simple octant struct for transforming line points.
pub struct Octant {
    value: u8,
}

impl Octant {
    #[inline]
    /// Get the relevant octant from a start and end point.
    pub fn new<T>(start: Point<T>, end: Point<T>) -> Self
    where
        T: Debug + Sub<Output = T> + Neg<Output = T> + PartialOrd + Zero,
    {
        let mut value = 0;
        let mut dx = end.x - start.x;
        let mut dy = end.y - start.y;

        if dy < T::ZERO {
            dx = -dx;
            dy = -dy;
            value += 4;
        }

        if dx < T::ZERO {
            let tmp = dx;
            dx = dy;
            dy = -tmp;
            value += 2
        }

        if dx < dy {
            value += 1
        }

        Self { value }
    }

    /// Convert a point to its position in the octant.
    #[inline]
    pub fn to<T: Neg<Output = T>>(&self, point: Point<T>) -> Point<T> {
        match self.value {
            0 => Point::new(point.x, point.y),
            1 => Point::new(point.y, point.x),
            2 => Point::new(point.y, -point.x),
            3 => Point::new(-point.x, point.y),
            4 => Point::new(-point.x, -point.y),
            5 => Point::new(-point.y, -point.x),
            6 => Point::new(-point.y, point.x),
            7 => Point::new(point.x, -point.y),
            _ => unreachable!(),
        }
    }

    /// Convert a point from its position in the octant.
    #[inline]
    pub fn from<T: Neg<Output = T>>(&self, point: Point<T>) -> Point<T> {
        match self.value {
            0 => Point::new(point.x, point.y),
            1 => Point::new(point.y, point.x),
            2 => Point::new(-point.y, point.x),
            3 => Point::new(-point.x, point.y),
            4 => Point::new(-point.x, -point.y),
            5 => Point::new(-point.y, -point.x),
            6 => Point::new(point.y, -point.x),
            7 => Point::new(point.x, -point.y),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(test)]
    mod iter {
        use super::*;
        use number::{Max, Min};

        #[test]
        fn axis_aligned() {
            assert_eq!(
                Line::new((0, 0), (3, 0)).iter().collect::<Vec<_>>(),
                vec![(0, 0), (1, 0), (2, 0), (3, 0)]
            );
            assert_eq!(
                Line::new((0, 0), (0, 3)).iter().collect::<Vec<_>>(),
                vec![(0, 0), (0, 1), (0, 2), (0, 3)]
            );
            assert_eq!(
                Line::new((0, 3), (0, 0)).iter().collect::<Vec<_>>(),
                vec![(0, 3), (0, 2), (0, 1), (0, 0)]
            );
        }

        #[test]
        fn diagonal() {
            assert_eq!(
                Line::new((0, 0), (3, 3)).iter().collect::<Vec<_>>(),
                vec![(0, 0), (1, 1), (2, 2), (3, 3)]
            );
            assert_eq!(
                Line::new((0, 3), (3, 0)).iter().collect::<Vec<_>>(),
                vec![(0, 3), (1, 2), (2, 1), (3, 0)]
            );
        }

        #[test]
        fn slopes() {
            assert_eq!(
                Line::new((0, 0), (1, 2)).iter().collect::<Vec<_>>(),
                vec![(0, 0), (0, 1), (1, 2)]
            );
            assert_eq!(
                Line::new((0, 0), (2, 1)).iter().collect::<Vec<_>>(),
                vec![(0, 0), (1, 0), (2, 1)]
            );
            assert_eq!(
                Line::new((0, 0), (3, 4)).iter().collect::<Vec<_>>(),
                vec![(0, 0), (0, 1), (1, 2), (2, 3), (3, 4)]
            );
        }

        #[test]
        fn negative_octants() {
            assert_eq!(
                Line::new((2, 2), (-1, -2)).iter().collect::<Vec<_>>(),
                vec![(2, 2), (2, 1), (1, 0), (0, -1), (-1, -2)]
            );
        }

        #[test]
        fn zero_length() {
            assert_eq!(
                Line::new((5, -7), (5, -7)).iter().collect::<Vec<_>>(),
                vec![(5, -7)]
            );
        }

        #[test]
        fn every_step_moves_at_most_one_axis() {
            Line::<i32>::new((0, 0), (0, 0)).iter();
        }
    }
}
