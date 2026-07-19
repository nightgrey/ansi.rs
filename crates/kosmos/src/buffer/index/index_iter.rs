//! Cell iterators for buffer indices — out-of-bounds tolerant.
//!
//! [`BufferIndexIter`] provides `iter()` / `iter_mut()` for every index type
//! that implements [`BufferIndex`]. Unlike the `get`-based methods, these
//! return empty iterators (not `None` / empty slices) when the index is out of
//! bounds, making them ergonomic for loops that should silently do nothing on
//! an invalid range.
//!
//! # Implementation strategy
//!
//! - **Single-cell indices** (`usize`, `Point`, `PointLike`) use the `Option`'s
//!   own `IntoIterator` — returns the cell 0 or 1 times.
//! - **Slice indices** (`Row`, `Range`, `RangeFull`) fall back to `&[]` on
//!   out-of-bounds, then iterate the resulting (possibly empty) slice.

use std::iter::FusedIterator;
use crate::{Buffer, BufferIndex, Cell};
use geometry::{Bounded, Point, PointLike, Rect, Resolve, Row, Step, Steps};
use std::ops;

/// A trait returning an iterator over cells.
///
/// Unlike [`BufferIndexExt`][crate::BufferIndexExt], this only requires
/// [`BufferIndex`], producing cell iterators directly from
/// [`BufferIndex::get`] / [`BufferIndex::get_mut`] without the
/// [`BufferIndexMany`][crate::BufferIndexMany] machinery. Out-of-bounds
/// indices yield an empty iterator.
pub trait BufferIndexIter {
    /// Returns an iterator over shared references to the cells covered by this
    /// index. Out-of-bounds indices produce an empty iterator.
    fn iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell>;

    /// Returns an iterator over mutable references to the cells covered by this
    /// index. Out-of-bounds indices produce an empty iterator.
    fn iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell>;
}

/// Single-cell indices (`Output = Cell`): the option's own iterator yields the
/// cell 0 or 1 times with an exact `size_hint` and no slice setup.
macro_rules! impl_single {
    ($($ty:ty),* $(,)?) => {$(
        impl BufferIndexIter for $ty {
            #[inline]
            fn iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
                self.get(context).into_iter()
            }

            #[inline]
            fn iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
                self.get_mut(context).into_iter()
            }
        }
    )*};
}

/// Slice indices (`Output = [Cell]`): fall back to an empty slice when out of
/// bounds, then iterate.
macro_rules! impl_slice {
    ($($ty:ty),* $(,)?) => {$(
        impl BufferIndexIter for $ty {
            #[inline]
            fn iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
                self.get(context).unwrap_or(&[]).iter()
            }

            #[inline]
            fn iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
                self.get_mut(context).unwrap_or(&mut []).iter_mut()
            }
        }
    )*};
}

/// Slice indices generic over the bound `T` (the range types).
macro_rules! impl_slice_generic {
    ($($ty:ty),* $(,)?) => {$(
        impl<T: BufferIndex<SliceIndex = usize>> BufferIndexIter for $ty {
            #[inline]
            fn iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
                self.get(context).unwrap_or(&[]).iter()
            }

            #[inline]
            fn iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
                self.get_mut(context).unwrap_or(&mut []).iter_mut()
            }
        }
    )*};
}

impl_single!(usize, i32,  u16, Point, PointLike, PointLike<usize>, PointLike<i32>);
impl_slice!(Row, ops::RangeFull);
impl_slice_generic!(
    ops::Range<T>,
    ops::RangeInclusive<T>,
    ops::RangeTo<T>,
    ops::RangeToInclusive<T>,
    ops::RangeFrom<T>,
);
impl BufferIndexIter for Rect {
    #[inline]
    fn iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
        BufferIndexRectIter { context: self, front: self.min, back: self.max }.map(|p| &context[p])
    }

    #[inline]
    fn iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
        BufferIndexRectIter { context: self, front: self.min, back: self.max }.map(|p| todo!())
    }
}

pub struct BufferIndexRectIter {
    context: Rect,
    front: Point,
    back: Point,
}
impl Iterator for BufferIndexRectIter {
    type Item = Point;

    fn next(&mut self) -> Option<Self::Item> {
        match self.context.forward_checked(self.front, 1) {
            Some(next) => {
                self.front = next;
                Some(next)
            }
            None => None,
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.front >= self.back {
            return (0, Some(0));
        }

        let current: usize = self.context.resolve(self.front);
        let remaining = self.context.len();
        let count = remaining - current;

        (count, Some(count))
    }

    #[inline]
    fn count(self) -> usize {
        if self.front >= self.back {
            return 0;
        }
        let current: usize = self.context.resolve(self.front);
        let remaining = self.context.len();
        remaining - current
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }

        if let Some(plus_n) = self.context.forward_checked(self.front, n)
            && plus_n < self.context.max()
        {
            self.front = self
                .context
                .forward_checked(plus_n, 1)
                .expect("`Step` invariants not upheld");
            return Some(self.front);
        }

        None
    }

    fn for_each<F>(self, mut f: F)
    where
        Self: Sized,
        F: FnMut(Self::Item),
    {
        if self.front >= self.back {
            return;
        }
        let mut point = self.front;
        while point.y < self.context.max_y() {
            while point.x < self.context.max_x() {
                f(point);
                point.x += 1;
            }
            point.x = self.context.min_x();
            point.y += 1;
        }
    }

    fn fold<Acc, F>(self, init: Acc, mut f: F) -> Acc
    where
        F: FnMut(Acc, Self::Item) -> Acc,
    {
        if self.front >= self.back {
            return init;
        }
        let mut acc = init;
        let mut pos = self.front;
        while pos.y < self.context.max_y() {
            while pos.x < self.context.max_x() {
                acc = f(acc, pos);
                pos.x += 1;
            }
            pos.x = self.context.min_x();
            pos.y += 1;
        }
        acc
    }

    fn max(mut self) -> Option<Self::Item> {
        self.next_back()
    }

    #[inline]
    fn min(mut self) -> Option<Self::Item> {
        self.next()
    }

    #[inline]
    fn is_sorted(self) -> bool {
        true
    }
}
impl DoubleEndedIterator for BufferIndexRectIter {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        if let Some(prev) = self.context.backward_checked(self.back, 1) {
            self.back = prev;
            Some(self.back)
        } else {
            let prev = self.front;
            self.front = self.back;
            Some(prev)
        }
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }

        if let Some(minus_n) = self.context.backward_checked(self.back, n)
            && minus_n < self.context.max()
        {
            self.back = self
                .context
                .backward_checked(minus_n, 1)
                .expect("underflow in `backward_checked`");
            return Some(self.back);
        }

        None
    }
}
impl ExactSizeIterator for BufferIndexRectIter {}
impl FusedIterator for BufferIndexRectIter {}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer() -> Buffer {
        // 3x2 grid of 'a'..'f'.
        Buffer::from_fn(3, 2, |row, col| {
            Cell::new(char::from(b'a' + (row * 3 + col) as u8))
        })
    }

    #[test]
    fn single_index_yields_one_cell() {
        let buf = buffer();
        assert_eq!(BufferIndexIter::iter(0usize, &buf).count(), 1);
        assert_eq!(BufferIndexIter::iter(Point::new(1, 0), &buf).count(), 1);
    }

    #[test]
    fn row_yields_full_width() {
        let buf = buffer();
        assert_eq!(BufferIndexIter::iter(Row(1), &buf).count(), 3);
    }

    #[test]
    fn range_yields_slice() {
        let buf = buffer();
        assert_eq!(BufferIndexIter::iter(0usize..3usize, &buf).count(), 3);
    }

    #[test]
    fn out_of_bounds_is_empty() {
        let buf = buffer();
        assert_eq!(BufferIndexIter::iter(999usize, &buf).count(), 0);
        assert_eq!(BufferIndexIter::iter(0usize..999usize, &buf).count(), 0);
    }

    #[test]
    fn iter_mut_can_write() {
        let mut buf = buffer();
        for cell in BufferIndexIter::iter_mut(Row(0), &mut buf) {
            *cell = Cell::new('z');
        }
        assert!(BufferIndexIter::iter(Row(0), &buf).all(|c| *c == Cell::new('z')));
    }
}
