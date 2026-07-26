use crate::{Bounded, Column, Point, Rect, Row};
use std::ops::{Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};
use number::{Number, Zero};

/// Resolve a context-dependent value.
///
/// Every [`Bounded`] type gains a family of `Resolve` impls that convert
/// between buffer-relative (`0`-origin) coordinates, flat indices, rows,
/// columns, and ranges thereof. Because a single input type can resolve to
/// several outputs, the target type usually has to be named at the call site.
///
/// # Example
///
/// ```rust
/// use geometry::{Resolve, Point, Size};
///
/// // Any `Bounded` type works as the context — here a 5×5 grid.
/// let grid = Size::new(5, 5);
///
/// // Coordinate → flat index, and back.
/// let index: usize = grid.resolve(Point::new(1, 2));
/// assert_eq!(index, 11); // 2 * 5 + 1
///
/// let point: Point = grid.resolve(11usize);
/// assert_eq!(point, Point::new(1, 2));
///
/// // Out-of-bounds inputs resolve to `None`.
/// let oob: Option<usize> = grid.try_resolve(Point::new(9, 0));
/// assert_eq!(oob, None);
/// ```
pub trait Resolve<T, U> {
    /// Given [`T`], resolve [`U`] within [`Self`].
    fn resolve(&self, value: T) -> U {
        unsafe { Self::try_resolve(self, value).unwrap_unchecked() }
    }
    /// If possible, given [`T`], resolve [`U`] within [`Self`].
    fn try_resolve(&self, value: T) -> Option<U>;
}

// Number
impl<N: Number, B: Bounded<N>> Resolve<N, Point<N>> for B {
    fn try_resolve(&self, value: N) -> Option<Point<N>> {
        if value < self.len() {
            Some(Point::new(value % self.width(), value / self.width()))
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<N, Row<N>> for B {
    fn try_resolve(&self, value: N) -> Option<Row<N>> {
        if value < self.len() {
            Some(Row(value / self.width()))
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<N, Column<N>> for B {
    fn try_resolve(&self, value: N) -> Option<Column<N>> {
        if value < self.len() {
            Some(Column(value % self.width()))
        } else {
            None
        }
    }
}


// Point
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Point<N1>, N2> for B {
    fn try_resolve(&self, value: Point<N1>) -> Option<N2> {
        if value.x < self.width() && value.y < self.height() {
            N2::try_from(value.y * self.width() + value.x)
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<Point<N>, Row<N>> for B {

    fn try_resolve(&self, value: Point<N>) -> Option<Row<N>> {
        if value.y < self.height() {
            Some(Row(value.y))
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<Point<N>, Column<N>> for B {
    fn try_resolve(&self, value: Point<N>) -> Option<Column<N>> {
        if value.x < self.width() {
            Some(Column(value.x))
        } else {
            None
        }
    }
}

// Row
impl<N: Number, B: Bounded<N>> Resolve<Row<N>, N> for B {
    fn try_resolve(&self, value: Row<N>) -> Option<N> {
        if value.into_inner() < self.height() {
            Some(value.into_inner() * self.width())
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<Row<N>, Point<N>> for B {
    fn try_resolve(&self, value: Row<N>) -> Option<Point<N>> {
        if value.into_inner() < self.height() {
            Some(Point::new(N::ZERO, value.into_inner()))
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<Row<N>, Column<N>> for B {

    fn try_resolve(&self, value: Row<N>) -> Option<Column<N>> {
        if value.into_inner() < self.height() {
            Some(Column::ZERO)
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<Row<N>, Range<N>> for B {
    fn try_resolve(&self, value: Row<N>) -> Option<Range<N>> {
        if value.into_inner() < self.height() {
            let start = self.resolve(value);
            let width = self.width();
            Some(start..start + width)
        } else {
            None
        }
    }
}

// Column
impl<N: Number, B: Bounded<N>> Resolve<Column<N>, Point<N>> for B {
    fn try_resolve(&self, value: Column<N>) -> Option<Point<N>> {
        if value.into_inner() < self.width() {
            Some(Point::new(value.into_inner(), N::ZERO))
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<Column<N>, N> for B {
    fn try_resolve(&self, value: Column<N>) -> Option<N> {
        if value.into_inner() < self.width() {
            Some(value.into_inner())
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<Column<N>, Row<N>> for B {
    fn try_resolve(&self, value: Column<N>) -> Option<Row<N>> {
        if (value.into_inner()) < self.width() {
            Some(Row::ZERO)
        } else {
            None
        }
    }
}

impl<T, U, R> Resolve<Range<T>, Range<U>> for R
where
    R: Resolve<T, U>,
{
    fn try_resolve(&self, value: Range<T>) -> Option<Range<U>> {
        let start = self.try_resolve(value.start)?;
        let end = self.try_resolve(value.end)?;
        Some(start..end)
    }
}

impl<B, T: Clone, U> Resolve<RangeInclusive<T>, RangeInclusive<U>> for B
where
    B: Resolve<T, U>,
{
    fn try_resolve(&self, value: RangeInclusive<T>) -> Option<RangeInclusive<U>> {
        let start = self.try_resolve(value.start().clone())?;
        let end = self.try_resolve(value.end().clone())?;
        Some(start..=end)
    }
}

impl<B, T, U> Resolve<RangeTo<T>, RangeTo<U>> for B
where
    B: Resolve<T, U>,
{
    fn try_resolve(&self, value: RangeTo<T>) -> Option<RangeTo<U>> {
        Some(..self.try_resolve(value.end)?)
    }
}

impl<B, T, U> Resolve<RangeToInclusive<T>, RangeToInclusive<U>> for B
where
    B: Resolve<T, U>,
{
    fn try_resolve(&self, value: RangeToInclusive<T>) -> Option<RangeToInclusive<U>> {
        Some(..=self.try_resolve(value.end)?)
    }
}

impl<B, T, U> Resolve<RangeFrom<T>, RangeFrom<U>> for B
where
    B: Resolve<T, U>,
{
    fn try_resolve(&self, value: RangeFrom<T>) -> Option<RangeFrom<U>> {
        Some(self.try_resolve(value.start)?..)
    }
}
impl<N: Number, B: Bounded<N>> Resolve<RangeFull, Range<N>> for B {
    fn try_resolve(&self, _: RangeFull) -> Option<Range<N>> {
        Some(N::ZERO..self.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Point, Rect};


    macro_rules! assert_resolve {
        ($value:expr => $expected:expr, $ty:ty) => {{
            let resolved: $ty = Rect::bounds(50, 50, 50, 50).resolve($value);
            assert_eq!(
                resolved, $expected,
                "expected {:?} but got {:?}",
                $expected, resolved
            );
        }};
        ($value:expr => $expected:expr) => {{
            let resolved = Rect::bounds(50, 50, 50, 50).resolve($value);
            assert_eq!(
                resolved, $expected,
                "expected {:?} but got {:?}",
                $expected, resolved
            );
        }};
    }

    #[test]
    fn resolve_index() {
        assert_resolve!(50 => Point::new(0, 1), Point);

        assert_resolve!(0 => Row(0), Row);

        assert_resolve!(49 => Row(0), Row);
        assert_resolve!(50 => Row(1), Row);
        assert_resolve!(99 => Row(1), Row);
        assert_resolve!(100 => Row(2), Row);

        assert_resolve!(0 => Column(0), Column);
        assert_resolve!(49 => Column(49), Column);
        assert_resolve!(50 => Column(0), Column);
        assert_resolve!(99 => Column(49), Column);
        assert_resolve!(100 => Column(0), Column);
    }

    #[test]
    fn resolve_row() {
        assert_resolve!(Row(0) => 0, usize);
        assert_resolve!(Row(25) => 50 * 25, usize);
        assert_resolve!(Row(50) => 50 * 50, usize);
        assert_resolve!(Row(10) => 50 * 10, usize);
    }

    #[test]
    fn resolve_column() {
        assert_resolve!(Column(0) => 0, usize);
        assert_resolve!(Column(25) => 25, usize);
        assert_resolve!(Column(50) => 50, usize);
        assert_resolve!(Column(10) => 10, usize);
    }

    #[test]
    fn resolve_ranges() {
        // assert_resolve!(0..50 => 0..50, Range<usize>);
        // assert_resolve!(50..100 => 50..100, Range<usize>);
        // assert_resolve!(100..150 => 100..150, Range<usize>);

        assert_resolve!(50 => Row(1), Row);
        assert_resolve!(0..50 => Row(0)..Row(1), Range<Row>);
        assert_resolve!(0..43 => Column(0)..Column(43), Range<Column>);
        assert_resolve!(Row(21)..Row(20) => Column(0)..Column(0), Range<Column>);
    }
}
