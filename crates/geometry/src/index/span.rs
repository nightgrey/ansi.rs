use crate::Point;
use number::{One, SaturatingSigned, SaturatingSub, SaturatingUnsigned, Signed, Unsigned, Zero};
use std::fmt::{Debug, Display, Formatter};
use std::marker::Destruct;
use std::ops::{Add, Range};
use thiserror::Error;

/// A 2D span in screen-space coordinates.
///
/// - `x` => left to right (column)
/// - `y` => top to bottom (row)
/// - `end` => top to bottom (row)
#[derive(Copy)]
#[derive_const(Clone, Default, PartialEq, Eq)]
pub struct Span<T = u16> {
    /// Vertical start position (row).
    pub y: T,
    /// Horizontal start position (column).
    pub x: T,
    /// Horizontal length (row).
    pub end: T,
}

const impl<T> Span<T> {
    /// Create a new span at the given coordinates.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use geometry::Span;
    /// let p = Span::new(5, 0..10);
    /// assert_eq!(p.y, 10);
    /// assert_eq!(p.x, 0);
    /// assert_eq!(p.end, 10);
    ///
    /// ```
    pub fn new(x: T, y: T, end: T) -> Self {
        Self { x, y, end }
    }

    pub fn at(x: T, y: T) -> Self
    where
        T: [const] Zero,
    {
        Self { x, y, end: T::ZERO }
    }

    pub fn with_end(mut self, x: T) -> Self
    where
        T: [const] Destruct,
    {
        self.end = x;
        self
    }

    pub fn range(&self) -> Range<Point<T>>
    where
        T: [const] Destruct + [const] Clone,
    {
        Point::new(self.x.clone(), self.y.clone())..Point::new(self.end.clone(), self.y.clone())
    }
}

const impl<T: [const] Unsigned> Span<T> {
    /// Convert both coordinates to the signed type, saturating at its bounds.
    pub fn saturating_cast_signed(self) -> Span<T::Signed> {
        Span {
            x: self.x.saturating_cast_signed(),
            y: self.y.saturating_cast_signed(),
            end: self.end.saturating_cast_signed(),
        }
    }
}

const impl<T: [const] Signed> Span<T> {
    /// Offset both coordinates by an unsigned value, saturating instead of overflowing.
    pub fn saturating_add_unsigned(self, rhs: T::Unsigned) -> Self {
        Self {
            x: self.x.saturating_add_unsigned(rhs),
            y: self.y.saturating_add_unsigned(rhs),
            end: self.end.saturating_add_unsigned(rhs),
        }
    }
}
const impl<T: [const] One> Span<T> {
    /// The span (1,1..1).
    pub const ONE: Self = Span {
        x: T::ONE,
        y: T::ONE,
        end: T::ONE,
    };
}

const impl<T: [const] Zero> Span<T> {
    /// The span (0,0..0).
    pub const ZERO: Self = Span {
        x: T::ZERO,
        y: T::ZERO,
        end: T::ZERO,
    };
}

const impl<T: [const] PartialOrd> PartialOrd for Span<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match self.y.partial_cmp(&other.y) {
            Some(std::cmp::Ordering::Equal) => match self.x.partial_cmp(&other.x) {
                Some(std::cmp::Ordering::Equal) => self.end.partial_cmp(&other.end),
                ord => ord,
            },
            ord => ord,
        }
    }
}

const impl<T: [const] Destruct> From<Span<T>> for Point<T> {
    fn from(value: Span<T>) -> Self {
        Point::new(value.x, value.y)
    }
}
const impl<T: [const] Destruct + [const] Clone + [const] Zero> From<Point<T>> for Span<T> {
    fn from(value: Point<T>) -> Self {
        Span::new(value.x, value.y, T::ZERO)
    }
}

const impl<T: [const] Destruct + [const] Add<T, Output = T> + [const] Clone> From<Span<T>>
    for Range<Point<T>>
{
    fn from(value: Span<T>) -> Self {
        Point::new(value.x.clone(), value.y.clone())..Point::new(value.x + value.end, value.y)
    }
}

const impl<
    T: [const] PartialEq + [const] Clone + [const] SaturatingSub<T, Output = T> + [const] Destruct,
> TryFrom<Range<Point<T>>> for Span<T>
{
    type Error = SpanError;

    fn try_from(value: Range<Point<T>>) -> Result<Self, Self::Error> {
        if value.start.y != value.end.y {
            return Err(SpanError::Invalid);
        }

        Ok(Span::new(
            value.start.x.clone(),
            value.start.y,
            value.end.x.saturating_sub(value.start.x),
        ))
    }
}

#[derive(Copy, Error, Debug)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum SpanError {
    #[error("range must start and end at same row")]
    Invalid,
}

impl<T: Display> Display for Span<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "({},{}..{})", self.x, self.y, self.end)
    }
}

impl<T: Debug> Debug for Span<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "({:?},{:?}..{:?})", self.x, self.y, self.end)
    }
}
