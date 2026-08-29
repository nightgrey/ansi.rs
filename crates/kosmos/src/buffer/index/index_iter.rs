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

use crate::{Buffer, BufferIndex, Cell};
use geometry::{Bounded, Point, PointLike, Rect, Resolve, Row, Step};
use std::iter::FusedIterator;
use std::marker::PhantomData;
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
    fn get_iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell>;

    /// Returns an iterator over mutable references to the cells covered by this
    /// index. Out-of-bounds indices produce an empty iterator.
    fn get_iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell>;
}

/// Single-cell indices (`Output = Cell`): the option's own iterator yields the
/// cell 0 or 1 times with an exact `size_hint` and no slice setup.
macro_rules! impl_single {
    ($($ty:ty),* $(,)?) => {$(
        impl BufferIndexIter for $ty {
            #[inline]
            fn get_iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
                self.get(context).into_iter()
            }

            #[inline]
            fn get_iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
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
            fn get_iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
                self.get(context).unwrap_or(&[]).iter()
            }

            #[inline]
            fn get_iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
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
            fn get_iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
                self.get(context).unwrap_or(&[]).iter()
            }

            #[inline]
            fn get_iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
                self.get_mut(context).unwrap_or(&mut []).iter_mut()
            }
        }
    )*};
}

impl_single!(
    usize,
    i32,
    u16,
    Point,
    PointLike,
    PointLike<usize>,
    PointLike<i32>
);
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
    fn get_iter(self, context: &Buffer) -> impl ExactSizeIterator<Item = &Cell> {
        BufferIndexRectIter::new(self).map(|p| &context[p])
    }

    #[inline]
    fn get_iter_mut(self, context: &mut Buffer) -> impl ExactSizeIterator<Item = &mut Cell> {
        BufferIndexRectIterMut {
            ptr: context.as_mut_slice().as_mut_ptr(),
            len: context.inner.len(),
            buffer_width: context.width() as usize,
            iter: BufferIndexRectIter::new(self),
            _marker: PhantomData,
        }
    }
}

/// [`BufferIndexRectIter`] over mutable cells.
///
/// Safe code cannot express this iterator: yielding `&'a mut Cell` from
/// `next(&mut self)` would need the `&mut self` borrow to re-lend the
/// field's `'a`, which no reborrow can do. The `slice::IterMut` shape solves
/// it — derive a raw pointer once, then yield each cell straight from the
/// pointer, never re-creating an intermediate `&mut Buffer` (which would
/// alias already-yielded cells).
pub struct BufferIndexRectIterMut<'a> {
    ptr: *mut Cell,
    len: usize,
    buffer_width: usize,
    iter: BufferIndexRectIter,
    _marker: PhantomData<&'a mut Buffer>,
}

impl<'a> Iterator for BufferIndexRectIterMut<'a> {
    type Item = &'a mut Cell;

    fn next(&mut self) -> Option<Self::Item> {
        let p = self.iter.next()?;
        let index = p.y as usize * self.buffer_width + p.x as usize;
        // Matches `Rect::iter`, which goes through the panicking `Index`
        // impl — an out-of-bounds rect is a caller bug, loudly.
        assert!(index < self.len, "rect extends past the buffer");
        // SAFETY: `ptr` was derived once from the `&'a mut Buffer` and the
        // buffer outlives the iterator. `iter` yields each point at most
        // once, so every call names a distinct cell and no two yielded
        // references alias. Sibling `&mut`s derived from the same raw
        // pointer do not invalidate each other.
        Some(unsafe { &mut *self.ptr.add(index) })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }

    #[inline]
    fn count(self) -> usize {
        self.iter.count()
    }
}

impl ExactSizeIterator for BufferIndexRectIterMut<'_> {
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl FusedIterator for BufferIndexRectIterMut<'_> {}

pub struct BufferIndexRectIter {
    context: Rect,
    front: usize,
    back: usize,
}
impl BufferIndexRectIter {
    pub fn new(rect: Rect) -> Self {
        BufferIndexRectIter {
            context: rect,
            front: 0,
            back: rect.len(),
        }
    }
    pub fn point(&mut self, i: usize) -> Point {
        Point::new(
            (i % self.context.width() as usize) as u16,
            (i / self.context.width() as usize) as u16,
        )
    }
}
impl Iterator for BufferIndexRectIter {
    type Item = Point;

    fn next(&mut self) -> Option<Self::Item> {
        if self.front == self.back {
            return None;
        }
        let i = self.front;
        self.front += 1;
        Some(self.point(i))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.back - self.front, Some(self.back - self.front))
    }

    #[inline]
    fn count(self) -> usize {
        self.back - self.front
    }
}
impl DoubleEndedIterator for BufferIndexRectIter {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.front == self.back {
            return None;
        }
        let i = self.back;
        self.back -= 1;
        Some(self.point(i))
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
        assert_eq!(BufferIndexIter::get_iter(0usize, &buf).count(), 1);
        assert_eq!(BufferIndexIter::get_iter(Point::new(1, 0), &buf).count(), 1);
    }

    #[test]
    fn row_yields_full_width() {
        let buf = buffer();
        assert_eq!(BufferIndexIter::get_iter(Row(1), &buf).count(), 3);
    }

    #[test]
    fn range_yields_slice() {
        let buf = buffer();
        assert_eq!(BufferIndexIter::get_iter(0usize..3usize, &buf).count(), 3);
    }

    #[test]
    fn out_of_bounds_is_empty() {
        let buf = buffer();
        assert_eq!(BufferIndexIter::get_iter(999usize, &buf).count(), 0);
        assert_eq!(BufferIndexIter::get_iter(0usize..999usize, &buf).count(), 0);
    }

    #[test]
    fn get_iter_mut_can_write() {
        let mut buf = buffer();
        for cell in BufferIndexIter::get_iter_mut(Row(0), &mut buf) {
            *cell = Cell::new('z');
        }
        assert!(BufferIndexIter::get_iter(Row(0), &buf).all(|c| *c == Cell::new('z')));
    }
}
