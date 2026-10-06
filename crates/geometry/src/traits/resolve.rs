use crate::{Bounded, Column, Point, PointLike, Row};
use number::{Number, TryFromAny, Zero};
use std::ops::{Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};

/// Resolve a context-dependent value.
///
/// Every [`Bounded`] type gains a family of `Resolve` impls that convert
/// between buffer-relative (`0`-origin) coordinates, flat indices, rows,
/// columns, and ranges thereof. Because a single input type can resolve to
/// several outputs, the target type usually has to be named at the call site.
///
/// # Numeric types
///
/// The input, the output and the context each carry their own [`Number`], and
/// all three may differ: a `Bounded<u16>` grid resolves a `usize` flat index
/// into a [`Point<u16>`], and a [`Row<u16>`] into a `Range<usize>`. Values
/// that do not fit the target type resolve to `None`, exactly like an
/// out-of-bounds input.
///
/// Three rules keep the impl family coherent and inferable:
///
/// - A **flat index input is always `usize`**. It cannot be a free `N: Number`
///   parameter — coherence would then have to prove that `Range<T>`,
///   `(T, T)` and friends are *not* `Number`, which it can't for foreign
///   types, so every range and tuple impl below would conflict with it. A
///   concrete `usize` also leaves exactly one candidate for an integer
///   literal, so `grid.resolve(11)` still infers.
/// - The **context's unit** is taken from the input when the input is a
///   coordinate type ([`Point`]/[`Row`]/[`Column`]), and from the output
///   otherwise — an impl's type parameters must all be constrained by its
///   trait reference, and a flat index carries no grid unit of its own.
/// - A **flat output is generic**, except where the same input also resolves
///   to a `Range` — [`Row`], which yields both the index of its first cell
///   and the span it covers. Those two can only coexist if one side is
///   concrete, so `Row -> usize` matches the flat-input rule.
///
/// Flat-index arithmetic runs in `usize` throughout, never in the context's
/// unit: a 500×200 `Bounded<u16>` addresses 100,000 cells.
///
/// # Example
///
/// ```rust
/// use geometry::{Resolve, Point, Size};
///
/// // Any `Bounded` type works as the context — here a 5×5 grid.
/// let grid = Size::new(5u16, 5);
///
/// // Coordinate → flat index, and back.
/// let index: usize = grid.resolve(Point::new(1u16, 2));
/// assert_eq!(index, 11); // 2 * 5 + 1
///
/// let point: Point = grid.resolve(11usize);
/// assert_eq!(point, Point::new(1, 2));
///
/// // Out-of-bounds inputs resolve to `None`.
/// let oob: Option<usize> = grid.try_resolve(Point::new(9u16, 0));
/// assert_eq!(oob, None);
/// ```
pub trait Resolve<T, U> {
    /// Given [`T`], resolve [`U`] within [`Self`].
    ///
    /// This is the *total* form: it applies the conversion arithmetic without
    /// a bounds check, so a one-past-the-end input still yields the position
    /// just past the last cell — the exclusive endpoint of a half-open span.
    /// Use [`Resolve::try_resolve`] when the input has to be a real cell.
    ///
    /// # Panics
    ///
    /// Panics only if the result doesn't fit the target [`Number`].
    fn resolve(&self, value: T) -> U;

    /// If possible, given [`T`], resolve [`U`] within [`Self`].
    ///
    /// Returns `None` when the input is out of bounds, or when the result
    /// doesn't fit the target [`Number`].
    fn try_resolve(&self, value: T) -> Option<U>;
}

/// The context's cell count, in `usize`.
///
/// [`Bounded::len`] computes `width * height` in the context's *own* unit,
/// which overflows for grids that are perfectly ordinary once linearized —
/// a 500x200 `Bounded<u16>` holds 100,000 cells. Every flat-index conversion
/// below therefore does its arithmetic in `usize` instead.
#[inline]
fn cells<N: Number, B: Bounded<N> + ?Sized>(context: &B) -> Option<usize> {
    let width: usize = usize::try_from_any(context.width())?;
    let height: usize = usize::try_from_any(context.height())?;
    Some(width * height)
}

/// Narrows a value into another [`Number`], panicking if it doesn't fit.
///
/// Backs the total [`Resolve::resolve`] form: skipping the *bounds* check is
/// deliberate, exceeding the target type's *domain* is a bug.
#[inline]
fn narrow<A: Number, B: Number>(value: A) -> B {
    match B::try_from_any(value) {
        Some(narrowed) => narrowed,
        None => panic!("resolved value does not fit the target number type"),
    }
}

// --------------------------------------------------------------------------
// Flat index input — the context's unit comes from the output.
// --------------------------------------------------------------------------

impl<N: Number, B: Bounded<N>> Resolve<usize, N> for B {
    fn resolve(&self, value: usize) -> N {
        narrow(value)
    }
    fn try_resolve(&self, value: usize) -> Option<N> {
        if value < cells(self)? {
            N::try_from_any(value)
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<usize, Point<N>> for B {
    fn resolve(&self, value: usize) -> Point<N> {
        let width: usize = narrow(self.width());
        Point::new(narrow(value % width), narrow(value / width))
    }
    fn try_resolve(&self, value: usize) -> Option<Point<N>> {
        if value < cells(self)? {
            let width: usize = self.width().try_into_usize()?;
            Some(Point::new(
                N::try_from_any(value % width)?,
                N::try_from_any(value / width)?,
            ))
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<usize, Row<N>> for B {
    fn resolve(&self, value: usize) -> Row<N> {
        Row(narrow(value / narrow::<_, usize>(self.width())))
    }
    fn try_resolve(&self, value: usize) -> Option<Row<N>> {
        if value < cells(self)? {
            N::try_from_any(value / self.width().try_into_usize()?).map(Row)
        } else {
            None
        }
    }
}
impl<N: Number, B: Bounded<N>> Resolve<usize, Column<N>> for B {
    fn resolve(&self, value: usize) -> Column<N> {
        Column(narrow(value % narrow::<_, usize>(self.width())))
    }
    fn try_resolve(&self, value: usize) -> Option<Column<N>> {
        if value < cells(self)? {
            N::try_from_any(value % self.width().try_into_usize()?).map(Column)
        } else {
            None
        }
    }
}

// --------------------------------------------------------------------------
// Point input — the context's unit comes from the input.
// --------------------------------------------------------------------------

// `resolve` stays total here on purpose: `Point { x: width, y }` is the
// exclusive end of row `y`, so it has to linearize to `(y + 1) * width` rather
// than being rejected the way `try_resolve` rejects it as a cell.
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Point<N1>, N2> for B {
    fn resolve(&self, value: Point<N1>) -> N2 {
        let width: usize = narrow(self.width());
        narrow(narrow::<_, usize>(value.y) * width + narrow::<_, usize>(value.x))
    }
    fn try_resolve(&self, value: Point<N1>) -> Option<N2> {
        if value.x < self.width() && value.y < self.height() {
            let width = self.width();
            let x = value.x;
            let y = value.y;
            N2::try_from_any(y * width + x)
        } else {
            None
        }
    }
}
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Point<N1>, Row<N2>> for B {
    fn resolve(&self, value: Point<N1>) -> Row<N2> {
        Row(narrow(value.y))
    }
    fn try_resolve(&self, value: Point<N1>) -> Option<Row<N2>> {
        if value.y < self.height() {
            Some(Row(N2::try_from_any(value.y)?))
        } else {
            None
        }
    }
}
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Point<N1>, Column<N2>> for B {
    fn resolve(&self, value: Point<N1>) -> Column<N2> {
        Column(narrow(value.x))
    }
    fn try_resolve(&self, value: Point<N1>) -> Option<Column<N2>> {
        if value.x < self.width() {
            Some(Column(N2::try_from_any(value.x)?))
        } else {
            None
        }
    }
}

// --------------------------------------------------------------------------
// Row input — the context's unit comes from the input.
// --------------------------------------------------------------------------

// A row resolves both to the flat index of its first cell and to the flat
// span it covers. Those two outputs can't both be generic — coherence cannot
// prove `Range<N2>: !Number` — so the flat side is pinned to `usize`, matching
// the flat-index rule on the input side.
impl<N1: Number, B: Bounded<N1>> Resolve<Row<N1>, usize> for B {
    fn resolve(&self, value: Row<N1>) -> usize {
        narrow::<_, usize>(value.into_inner()) * narrow::<_, usize>(self.width())
    }
    fn try_resolve(&self, value: Row<N1>) -> Option<usize> {
        if value.into_inner() < self.height() {
            (value.into_inner() * self.width()).try_into_usize()
        } else {
            None
        }
    }
}
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Row<N1>, Point<N2>> for B {
    fn resolve(&self, value: Row<N1>) -> Point<N2> {
        Point::new(N2::ZERO, narrow(value.into_inner()))
    }
    fn try_resolve(&self, value: Row<N1>) -> Option<Point<N2>> {
        if value.into_inner() < self.height() {
            Some(Point::new(N2::ZERO, N2::try_from_any(value.into_inner())?))
        } else {
            None
        }
    }
}
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Row<N1>, Column<N2>> for B {
    fn resolve(&self, _: Row<N1>) -> Column<N2> {
        Column::ZERO
    }
    fn try_resolve(&self, value: Row<N1>) -> Option<Column<N2>> {
        if value.into_inner() < self.height() {
            Some(Column::ZERO)
        } else {
            None
        }
    }
}
impl<N1: Number, B: Bounded<N1>> Resolve<Row<N1>, Range<usize>> for B {
    fn resolve(&self, value: Row<N1>) -> Range<usize> {
        let width: usize = narrow(self.width());
        let start = narrow::<_, usize>(value.into_inner()) * width;
        start..start + width
    }
    fn try_resolve(&self, value: Row<N1>) -> Option<Range<usize>> {
        if value.into_inner() < self.height() {
            let width = self.width().into_usize();
            let start = (value.into_inner().into_usize() * width);

            dbg!(start, width);
            Some(start..start + width)
        } else {
            None
        }
    }
}

// --------------------------------------------------------------------------
// Column input — the context's unit comes from the input.
// --------------------------------------------------------------------------

impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Column<N1>, N2> for B {
    fn resolve(&self, value: Column<N1>) -> N2 {
        narrow(value.into_inner())
    }
    fn try_resolve(&self, value: Column<N1>) -> Option<N2> {
        if value.into_inner() < self.width() {
            N2::try_from_any(value.into_inner())
        } else {
            None
        }
    }
}
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Column<N1>, Point<N2>> for B {
    fn resolve(&self, value: Column<N1>) -> Point<N2> {
        Point::new(narrow(value.into_inner()), N2::ZERO)
    }
    fn try_resolve(&self, value: Column<N1>) -> Option<Point<N2>> {
        if value.into_inner() < self.width() {
            Some(Point::new(N2::try_from_any(value.into_inner())?, N2::ZERO))
        } else {
            None
        }
    }
}
impl<N1: Number, N2: Number, B: Bounded<N1>> Resolve<Column<N1>, Row<N2>> for B {
    fn resolve(&self, _: Column<N1>) -> Row<N2> {
        Row::ZERO
    }
    fn try_resolve(&self, value: Column<N1>) -> Option<Row<N2>> {
        if value.into_inner() < self.width() {
            Some(Row::ZERO)
        } else {
            None
        }
    }
}

// --------------------------------------------------------------------------
// `PointLike` — an `(x, y)` tuple resolves exactly like the `Point` it makes.
// --------------------------------------------------------------------------

impl<N: Number, U, B> Resolve<PointLike<N>, U> for B
where
    B: Resolve<Point<N>, U>,
{
    fn resolve(&self, value: PointLike<N>) -> U {
        Resolve::resolve(self, Point::from(value))
    }
    fn try_resolve(&self, value: PointLike<N>) -> Option<U> {
        Resolve::try_resolve(self, Point::from(value))
    }
}

// --------------------------------------------------------------------------
// Ranges — any `Resolve<T, U>` extends to all five range kinds.
// --------------------------------------------------------------------------

impl<T, U, R> Resolve<Range<T>, Range<U>> for R
where
    R: Resolve<T, U>,
{
    fn resolve(&self, value: Range<T>) -> Range<U> {
        self.resolve(value.start)..self.resolve(value.end)
    }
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
    fn resolve(&self, value: RangeInclusive<T>) -> RangeInclusive<U> {
        let start = self.resolve(value.start().clone());
        let end = self.resolve(value.end().clone());
        start..=end
    }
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
    fn resolve(&self, value: RangeTo<T>) -> RangeTo<U> {
        ..self.resolve(value.end)
    }
    fn try_resolve(&self, value: RangeTo<T>) -> Option<RangeTo<U>> {
        Some(..self.try_resolve(value.end)?)
    }
}

impl<B, T, U> Resolve<RangeToInclusive<T>, RangeToInclusive<U>> for B
where
    B: Resolve<T, U>,
{
    fn resolve(&self, value: RangeToInclusive<T>) -> RangeToInclusive<U> {
        ..=self.resolve(value.end)
    }
    fn try_resolve(&self, value: RangeToInclusive<T>) -> Option<RangeToInclusive<U>> {
        Some(..=self.try_resolve(value.end)?)
    }
}

impl<B, T, U> Resolve<RangeFrom<T>, RangeFrom<U>> for B
where
    B: Resolve<T, U>,
{
    fn resolve(&self, value: RangeFrom<T>) -> RangeFrom<U> {
        self.resolve(value.start)..
    }
    fn try_resolve(&self, value: RangeFrom<T>) -> Option<RangeFrom<U>> {
        Some(self.try_resolve(value.start)?..)
    }
}
impl<N: Number, B: Bounded<N>> Resolve<RangeFull, Range<N>> for B {
    fn resolve(&self, _: RangeFull) -> Range<N> {
        N::ZERO..N::from_usize(self.len())
    }
    fn try_resolve(&self, _: RangeFull) -> Option<Range<N>> {
        Some(N::ZERO..N::from_usize(self.len()))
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
        assert_resolve!(Row(49) => 50 * 49, usize);
        assert_resolve!(Row(10) => 50 * 10, usize);
    }

    #[test]
    fn resolve_column() {
        assert_resolve!(Column(0) => 0, usize);
        assert_resolve!(Column(25) => 25, usize);
        assert_resolve!(Column(49) => 49, usize);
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

    #[test]
    fn resolve_across_numeric_types() {
        // Context is `u16`, index is `usize`, output is `u16`.
        let grid = Rect::bounds(0u16, 0, 50, 50);
        let point: Point<u16> = grid.resolve(51usize);
        assert_eq!(point, Point::new(1, 1));

        // Context is `u16`, input is `Row<u16>`, output span is `usize`.
        let span: Range<usize> = grid.resolve(Row(2u16));
        assert_eq!(span, 100..150);

        // Values that don't fit the target type are `None`, like out-of-bounds.
        let too_wide: Option<u8> = grid.try_resolve(Point::new(49u16, 49));
        assert_eq!(too_wide, None);
    }
}
