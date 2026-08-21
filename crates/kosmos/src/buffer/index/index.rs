//! Grid-aware indexing trait — the foundation of `Buffer` access.
//!
//! # Design
//!
//! [`BufferIndex`] is the common interface that lets a [`Buffer`] accept many
//! different index types — `usize`, [`Point`], [`PointLike`], [`Row`], and all
//! `std::ops::Range` variants — through a single `[]` operator. This is
//! achieved by converting every index into a concrete [`SliceIndex`] for the
//! underlying `Vec<Cell>` before the actual lookup.
//!
//! The trait is layered with extensions:
//!
//! - [`BufferIndex`] (this module) — raw [`SliceIndex`] conversion and
//!   checked/unchecked access.
//! - [`BufferIndexMany`](super::BufferIndexMany) — extends single-cell indices
//!   to return `&[Cell]` / `&mut [Cell]` slices.
//! - [`BufferIndexExt`](super::BufferIndexExt) — geometry queries (`x`, `y`,
//!   `within`, …) and conversions to `Point` / `Range`.
//! - [`BufferIndexIter`](super::BufferIndexIter) — cell iterators with
//!   out-of-bounds tolerance.
//!
//! # Single-cell vs. slice access
//!
//! - Point-like indices (`usize`, `Point`, `PointLike`) have `Output = Cell`
//!   and `SliceIndex = usize` — direct single-element access.
//! - Range-like indices (`Row`, `Range<T>`, …) have `Output = [Cell]` and the
//!   corresponding slice index — they return cell slices.
//!
//! # Bounds semantics
//!
//! Checked access ([`get`](BufferIndex::get) / [`get_mut`](BufferIndex::get_mut))
//! and panicking access ([`index`](BufferIndex::index) /
//! [`index_mut`].`, `..b`) address the flat span between
//!   their resolved endpoints, which are linear positions and may sit on the
//!   one-past-the-end bounda(BufferIndex::index_mut)) validate at the *grid* level via
// //! [`validate`](BufferIndex::validate) before the flat slice lookup:
// //!
// //! - A point names a cell: it must satisfy `x < width && y < height`. A point
// //!   past the row edge never aliases into the next row (the flat
// //!   `y * width + x` of `(250, 0)` on a 200-wide buffer lands on `(50, 1)` —
// //!   checked access refuses it instead).
// //! - Inclusive ranges (`a..=b`, `..=b`) *include* their endpoints, so those
// //!   must name valid cells too. `Point { x: 0, y: 0 }..=Point { x: 200, y: 100 }`
// //!   on a 200×100 buffer is out of bounds — its bottom-right cell is
// //!   `(199, 99)`.
// //! - Half-open ranges (`a..b`, `a.ry — `Point { x: width, y }` is the exclusive end
//!   of row `y` (this is what [`Buffer::set_line`] builds). Only the resolved
//!   flat range is bounds-checked, exactly like slice indexing.
//!
//! The `unsafe` `get_unchecked` accessors skip every check, as documented.

use crate::{Buffer, Cell};
use geometry::{Point, PointLike, Resolve, Row};
use std::fmt::Debug;
use std::ops;
use std::slice::SliceIndex;

/// Narrow a coordinate to `u16`, saturating anything that does not fit
/// (negative, or larger than `u16::MAX`) to `u16::MAX`.
///
/// `u16::MAX` is a safe "always out of bounds" sentinel: a buffer's
/// `width`/`height` are `u16` themselves, so no valid cell has a coordinate
/// equal to `u16::MAX` (bounds are exclusive). Truncating with `as u16`
/// instead wrapped — `(65_536, 0)` became `(0, 0)` and addressed a real cell.
#[inline]
fn saturate_coordinate(value: impl TryInto<u16>) -> u16 {
    value.try_into().unwrap_or(u16::MAX)
}

/// A value that can be used to index into a [`Buffer`].
///
/// The trait maps logical grid locations (points, rows, ranges) onto the
/// underlying flat `Vec<Cell>` storage through [`SliceIndex`]. Every
/// implementation provides checked ([`get`](Self::get) / [`get_mut`](Self::get_mut)),
/// unsafe unchecked, and panicking ([`index`](Self::index) / [`index_mut`](Self::index_mut))
/// access. The [`Buffer`] type implements `Index<I>` and `IndexMut<I>` for all
/// `I: BufferIndex` so you can write `buf[(x, y)]` or `buf[0..10]` naturally.
///
/// # Type parameters
///
/// - `Output` — the access type: [`Cell`] for single-cell indices, `[Cell]` for
///   slice indices.
/// - `SliceIndex` — the concrete `std::slice::SliceIndex` implementation used
///   to access the backing `Vec<Cell>`.
pub trait BufferIndex: Clone + Debug {
    type Output: ?Sized;
    type SliceIndex: SliceIndex<[Cell], Output = Self::Output>;

    /// Returns the [`SliceIndex`][`Self::SliceIndex`] for this location.
    ///
    /// This method does not perform any bounds checking.
    fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex;

    /// Returns `self` as a [`SliceIndex`][`Self::SliceIndex`].
    ///
    /// This method does not perform any bounds checking.
    fn as_slice_index(&self, context: &Buffer) -> Self::SliceIndex {
        self.clone().into_slice_index(context)
    }

    /// Grid-level validity of this index — the pre-check run by [`get`],
    /// [`get_mut`], [`index`], and [`index_mut`] *before* the flat slice
    /// lookup (which still enforces flat bounds afterwards).
    ///
    /// Point-like indices override this to require `x < width && y < height`,
    /// so a point past the row edge is rejected rather than aliased into the
    /// next row. Inclusive ranges check both named endpoints. The default
    /// accepts everything, deferring entirely to the flat bounds check —
    /// right for flat `usize` indices and half-open ranges, whose endpoints
    /// are linear positions (see the module docs).
    ///
    /// [`get`]: Self::get
    /// [`get_mut`]: Self::get_mut
    /// [`index`]: Self::index
    /// [`index_mut`]: Self::index_mut
    #[inline]
    fn validate(&self, _context: &Buffer) -> bool {
        true
    }

    /// Returns a shared reference to the output at this location, if in
    /// bounds.
    #[inline]
    fn get(self, context: &Buffer) -> Option<&Self::Output> {
        if !self.validate(context) {
            return None;
        }
        SliceIndex::get(self.into_slice_index(context), context)
    }

    /// Returns a mutable reference to the output at this location, if in
    /// bounds.
    #[inline]
    fn get_mut(self, context: &mut Buffer) -> Option<&mut Self::Output> {
        if !self.validate(context) {
            return None;
        }
        SliceIndex::get_mut(self.into_slice_index(context), context)
    }

    /// Returns a pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[inline]
    unsafe fn get_unchecked(self, context: &Buffer) -> *const Self::Output {
        unsafe { SliceIndex::get_unchecked(self.into_slice_index(context), context.as_ref()) }
    }
    /// Returns a mutable pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[inline]
    unsafe fn get_unchecked_mut(self, context: &mut Buffer) -> *mut Self::Output {
        unsafe { SliceIndex::get_unchecked_mut(self.into_slice_index(context), context.as_mut()) }
    }

    /// Returns a shared reference to the output at this location, panicking
    /// if out of bounds.
    #[track_caller]
    #[inline]
    fn index(self, context: &Buffer) -> &Self::Output {
        assert!(
            self.validate(context),
            "index out of bounds: the buffer is {:?}x{:?} but the index is {:?}",
            context.width(),
            context.height(),
            self
        );
        unsafe {
            SliceIndex::get_unchecked(self.into_slice_index(context), context.as_ref())
                .as_ref_unchecked()
        }
    }

    /// Returns a mutable reference to the output at this location, panicking
    /// if out of bounds.
    #[track_caller]
    #[inline]
    fn index_mut(self, context: &mut Buffer) -> &mut Self::Output {
        assert!(
            self.validate(context),
            "index out of bounds: the buffer is {:?}x{:?} but the index is {:?}",
            context.width(),
            context.height(),
            self
        );
        unsafe {
            SliceIndex::get_unchecked_mut(self.into_slice_index(context), context.as_mut())
                .as_mut_unchecked()
        }
    }
}

impl BufferIndex for usize {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, _: &Buffer) -> usize {
        self
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(*self, context)
    }
}

impl BufferIndex for u16 {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(self as usize, context)
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> usize {
        BufferIndex::as_slice_index(&(*self as usize), context)
    }
}
impl BufferIndex for i32 {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(self as usize, context)
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> usize {
        BufferIndex::as_slice_index(&(*self as usize), context)
    }
}

impl BufferIndex for Point {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        context.resolve(self)
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(*self, context)
    }

    #[inline]
    fn validate(&self, context: &Buffer) -> bool {
        self.x < context.width() && self.y < context.height()
    }
}

impl BufferIndex for PointLike<u16> {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        context.resolve(self)
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(*self, context)
    }

    #[inline]
    fn validate(&self, context: &Buffer) -> bool {
        self.0 < context.width() && self.1 < context.height()
    }
}

impl BufferIndex for PointLike<i32> {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(
            (
                self.0.try_into().unwrap_or(u16::MAX),
                self.1.try_into().unwrap_or(u16::MAX),
            ),
            context,
        )
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(*self, context)
    }

    #[inline]
    fn validate(&self, context: &Buffer) -> bool {
        (
            self.0.try_into().unwrap_or(u16::MAX),
            self.1.try_into().unwrap_or(u16::MAX),
        )
            .validate(context)
    }
}

impl BufferIndex for PointLike<usize> {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(
            (
                self.0.try_into().unwrap_or(u16::MAX),
                self.1.try_into().unwrap_or(u16::MAX),
            ),
            context,
        )
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> usize {
        BufferIndex::into_slice_index(*self, context)
    }

    #[inline]
    fn validate(&self, context: &Buffer) -> bool {
        (
            self.0.try_into().unwrap_or(u16::MAX),
            self.1.try_into().unwrap_or(u16::MAX),
        )
            .validate(context)
    }
}

impl BufferIndex for Row {
    type Output = [Cell];
    type SliceIndex = ops::Range<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> ops::Range<usize> {
        context.resolve(self)
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> ops::Range<usize> {
        BufferIndex::into_slice_index(*self, context)
    }

    #[inline]
    fn validate(&self, context: &Buffer) -> bool {
        // The flat range mostly catches this on its own, but not on a
        // zero-width buffer, where every row resolves to the empty (and
        // always-valid) range `0..0`.
        self.into_inner() < context.height()
    }
}

/// Half-open range: the flat span between two linear positions. The endpoints
/// are deliberately *not* grid-checked — `Point { x: width, y }` is the legal
/// one-past-the-end boundary of row `y` (see the module docs).
impl<T: BufferIndex<SliceIndex = usize>> BufferIndex for ops::Range<T> {
    type Output = [Cell];
    type SliceIndex = ops::Range<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> ops::Range<usize> {
        let start = self.start.into_slice_index(context);
        let end = self.end.into_slice_index(context);
        start..end
    }
}

/// Inclusive range: both endpoints are *included*, so both must name valid
/// cells — `a..=Point { x: width, y }` is out of bounds even when the flat
/// arithmetic happens to land inside the buffer.
impl<T: BufferIndex<SliceIndex = usize>> BufferIndex for ops::RangeInclusive<T> {
    type Output = [Cell];
    type SliceIndex = ops::RangeInclusive<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> ops::RangeInclusive<usize> {
        let start = self.start().as_slice_index(context);
        let end = self.end().as_slice_index(context);
        start..=end
    }

    #[inline]
    fn validate(&self, context: &Buffer) -> bool {
        self.start().validate(context) && self.end().validate(context)
    }
}

impl<T: BufferIndex<SliceIndex = usize>> BufferIndex for ops::RangeTo<T> {
    type Output = [Cell];
    type SliceIndex = ops::RangeTo<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> ops::RangeTo<usize> {
        let end = self.end.into_slice_index(context);
        ..end
    }
}

/// Inclusive range: the end is *included* and must name a valid cell, like
/// [`RangeInclusive`](ops::RangeInclusive).
impl<T: BufferIndex<SliceIndex = usize>> BufferIndex for ops::RangeToInclusive<T> {
    type Output = [Cell];
    type SliceIndex = ops::RangeToInclusive<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> ops::RangeToInclusive<usize> {
        let end = self.end.into_slice_index(context);
        ..=end
    }

    #[inline]
    fn validate(&self, context: &Buffer) -> bool {
        self.end.validate(context)
    }
}
impl<T: BufferIndex<SliceIndex = usize>> BufferIndex for ops::RangeFrom<T> {
    type Output = [Cell];
    type SliceIndex = ops::RangeFrom<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> ops::RangeFrom<usize> {
        let start = self.start.into_slice_index(context);
        start..
    }
}

impl BufferIndex for ops::RangeFull {
    type Output = [Cell];
    type SliceIndex = ops::RangeFull;

    #[inline]
    fn into_slice_index(self, _: &Buffer) -> ops::RangeFull {
        ..
    }

    #[inline]
    fn as_slice_index(&self, context: &Buffer) -> ops::RangeFull {
        BufferIndex::into_slice_index(*self, context)
    }
}

impl<I: BufferIndex> ops::Index<I> for Buffer {
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        BufferIndex::index(index, self)
    }
}

impl<I: BufferIndex> ops::IndexMut<I> for Buffer {
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        BufferIndex::index_mut(index, self)
    }
}
#[track_caller]
fn buffer_index_fail<B: BufferIndex>(index: B, width: u16, height: u16) -> ! {
    panic!(
        "index {:?} is out of range for a {width}×{height} buffer",
        index,
        width = width,
        height = height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 200×100 grid from the review example: 20 000 cells, valid
    /// coordinates `x < 200`, `y < 100`, bottom-right cell `(199, 99)`.
    fn buffer() -> Buffer {
        Buffer::empty(200, 100)
    }

    #[test]
    fn points_within_the_grid() {
        let buf = buffer();
        assert!(buf.get(Point::new(0, 0)).is_some());
        assert!(buf.get(Point::new(199, 99)).is_some());
        assert!(buf.get((199u16, 99u16)).is_some());
        assert!(buf.get((199usize, 99usize)).is_some());
        assert!(buf.get((199i32, 99i32)).is_some());
    }

    #[test]
    fn point_past_the_row_edge_does_not_alias_the_next_row() {
        let mut buf = buffer();
        // `y * width + x` of (200, 0) is 200 — flat-in-bounds, but it is cell
        // (0, 1). Checked access must refuse, not hand back the wrong cell.
        assert!(buf.get(Point::new(200, 0)).is_none());
        assert!(buf.get(Point::new(250, 50)).is_none());
        assert!(buf.get_mut(Point::new(250, 50)).is_none());
        assert!(buf.get((200u16, 0u16)).is_none());
        assert!(buf.get_many(Point::new(200, 0)).is_none());
        assert!(buf.get_many_mut(Point::new(200, 0)).is_none());
    }

    #[test]
    fn point_past_the_bottom_edge() {
        let buf = buffer();
        assert!(buf.get(Point::new(0, 100)).is_none());
        assert!(buf.get(Point::new(199, 100)).is_none());
    }

    #[test]
    fn negative_and_oversized_coordinates_are_rejected() {
        let buf = buffer();
        assert!(buf.get((-1i32, 0i32)).is_none());
        assert!(buf.get((0i32, -1i32)).is_none());
        // 65 536 used to truncate (`as u16`) to 0 and read cell (0, 0).
        assert!(buf.get((65_536usize, 0usize)).is_none());
        assert!(buf.get((0usize, 65_536usize)).is_none());
        assert!(buf.get((i32::MIN, i32::MIN)).is_none());
        assert!(buf.get((usize::MAX, usize::MAX)).is_none());
    }

    #[test]
    fn inclusive_range_over_valid_cells() {
        let buf = buffer();
        // Inclusive of the bottom-right cell: the whole buffer.
        let all = buf
            .get(Point::new(0, 0)..=Point::new(199, 99))
            .expect("(199, 99) is the last cell");
        assert_eq!(all.len(), 20_000);
        assert_eq!(
            buf.get(..=Point::new(199, 99)).map(<[Cell]>::len),
            Some(20_000)
        );
    }

    #[test]
    fn inclusive_range_to_the_grid_size_is_out_of_bounds() {
        let buf = buffer();
        // The review example: (200, 100) is not a cell of a 200×100 buffer.
        assert!(buf.get(Point::new(0, 0)..=Point::new(200, 100)).is_none());
        assert!(buf.get(..=Point::new(200, 100)).is_none());
        // An end past the row edge whose flat index still lands inside the
        // buffer (10 200 < 20 000) used to return an aliased span silently.
        assert!(buf.get(Point::new(0, 0)..=Point::new(200, 50)).is_none());
    }

    #[test]
    #[should_panic(expected = "index out of bounds: the buffer is 200x100")]
    fn inclusive_range_to_the_grid_size_panics_via_index() {
        let buf = buffer();
        let _ = &buf[Point::new(0, 0)..=Point::new(200, 100)];
    }

    #[test]
    #[should_panic(expected = "index out of bounds: the buffer is 200x100")]
    fn aliasing_point_panics_via_index() {
        let buf = buffer();
        let _ = &buf[Point::new(200, 0)];
    }

    #[test]
    fn half_open_ranges_may_end_one_past_the_grid() {
        let buf = buffer();
        // `x == width` is the exclusive end of a row — the boundary
        // `Buffer::set_line` builds. It must stay legal for `a..b`.
        let row0 = buf
            .get(Point::new(0, 0)..Point::new(200, 0))
            .expect("one-past-the-row exclusive end");
        assert_eq!(row0.len(), 200);
        // One past the last cell: the whole buffer.
        let all = buf.get(Point::new(0, 0)..Point::new(0, 100)).unwrap();
        assert_eq!(all.len(), 20_000);
        assert_eq!(buf.get(Point::new(0, 99)..).map(<[Cell]>::len), Some(200));
    }

    #[test]
    fn row_bounds() {
        let buf = buffer();
        assert_eq!(buf.get(Row(99)).map(<[Cell]>::len), Some(200));
        assert!(buf.get(Row(100)).is_none());
        // On a zero-sized buffer every row used to resolve to the flat range
        // `0..0`, which is "in bounds" for the empty slice.
        assert!(Buffer::EMPTY.get(Row(0)).is_none());
    }

    #[test]
    fn flat_indices_keep_slice_semantics() {
        let buf = buffer();
        assert!(buf.get(19_999usize).is_some());
        assert!(buf.get(20_000usize).is_none());
        assert!(buf.get(0usize..20_000).is_some());
        assert!(buf.get(0usize..20_001).is_none());
        assert!(buf.get(0usize..=19_999).is_some());
        assert!(buf.get(0usize..=20_000).is_none());
        assert!(buf.get(0usize..=usize::MAX).is_none());
        assert!(buf.get(..).map(<[Cell]>::len) == Some(20_000));
    }

    #[test]
    fn checked_mutation_writes_the_addressed_cell() {
        let mut buf = buffer();
        *buf.get_mut(Point::new(199, 99)).unwrap() = Cell::new('x');
        assert_eq!(buf[19_999usize], Cell::new('x'));
        buf[(0u16, 1u16)] = Cell::new('y');
        assert_eq!(buf[200usize], Cell::new('y'));
    }

    #[test]
    fn iterators_stay_out_of_bounds_tolerant() {
        let buf = buffer();
        assert_eq!(buf.get_iter(Point::new(200, 0)).count(), 0);
        let example = Point::new(0, 0)..=Point::new(200, 100);
        assert_eq!(buf.get_iter(example).count(), 0);
        let full = Point::new(0, 0)..=Point::new(199, 99);
        assert_eq!(buf.get_iter(full).count(), 20_000);
    }
}
