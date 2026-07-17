use crate::{Nested, NestedIter, NestedIterMut, NestedFixedMut, Offset};
use core::ops::{Index, IndexMut};
use std::fmt::{Debug, Display};
use std::slice::SliceIndex;

/// A mutable borrowed view into a nested collection.
///
/// [`NestedSliceMut`] stores multiple groups of elements efficiently by keeping all
/// elements in a single contiguous buffer, with a separate index array tracking
/// where each group begins and ends. This avoids per-group allocations while
/// still providing slice-based access to individual groups.
///
/// Elements can be mutated in place, but the view borrows fixed-length slices,
/// so groups can neither be added nor removed: it implements [`NestedFixedMut`] but
/// not [`NestedGrow`](crate::NestedFixedMut).
///
/// It also cannot implement [`NestedView`](crate::NestedFrom) — a mutable view
/// cannot be built from the shared references that trait takes — so it keeps
/// the inherent [`from_raw`](Self::from_raw) constructor.
pub struct NestedSliceMut<'a, T, O: Offset = usize> {
    pub(super) values: &'a mut [T],
    pub(super) starts: &'a mut [O],
}

/// Compares group-wise, like [`NestedSlice`](crate::NestedSlice).
impl<'b, T: PartialEq, O: Offset> PartialEq<NestedSliceMut<'b, T, O>> for NestedSliceMut<'_, T, O> {
    fn eq(&self, other: &NestedSliceMut<'b, T, O>) -> bool {
        self.borrow() == other.borrow()
    }
}

impl<T: Eq, O: Offset> Eq for NestedSliceMut<'_, T, O> {}

impl<'a, T, O: Offset> NestedSliceMut<'a, T, O> {
    #[inline]
    pub fn from_raw(values: &'a mut [T], starts: &'a mut [O]) -> Self {
        debug_assert!(
            if starts.is_empty() {
                values.is_empty()
            } else {
                starts.last().map(|s| s.to_usize()) == Some(values.len())
            },
            "Invalid parts for nested slice. Starts: {:?}, Values: {:?}",
            starts,
            values.len()
        );
        Self { values, starts }
    }

    /// Reborrows the view, yielding a new [`NestedSliceMut`] with a shorter lifetime.
    #[inline]
    pub fn reborrow(&mut self) -> NestedSliceMut<'_, T, O> {
        NestedSliceMut {
            values: &mut *self.values,
            starts: &mut *self.starts,
        }
    }
}

impl<T, O: Offset> Nested<T, O> for NestedSliceMut<'_, T, O> {
    #[inline]
    fn values(&self) -> &[T] {
        self.values
    }

    #[inline]
    fn starts(&self) -> &[O] {
        self.starts
    }
}

impl<T, O: Offset> NestedFixedMut<T, O> for NestedSliceMut<'_, T, O> {
    #[inline]
    fn values_mut(&mut self) -> &mut [T] {
        &mut *self.values
    }

    #[inline]
    fn borrow_mut(&mut self) -> NestedSliceMut<'_, T, O> {
        self.reborrow()
    }
}

impl<T, O: Offset> Default for NestedSliceMut<'_, T, O> {
    #[inline]
    fn default() -> Self {
        Self {
            values: &mut [],
            starts: &mut [],
        }
    }
}

impl<T: Debug, O: Offset> Debug for NestedSliceMut<'_, T, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.borrow(), f)
    }
}

impl<T: Debug, O: Offset> Display for NestedSliceMut<'_, T, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}

/// Consumes the view, yielding mutable group slices that live for the view's
/// full lifetime `'a`.
impl<'a, T, O: Offset> IntoIterator for NestedSliceMut<'a, T, O> {
    type Item = &'a mut [T];
    type IntoIter = NestedIterMut<'a, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        NestedIterMut::from_parts(self.starts, self.values)
    }
}

impl<'b, T, O: Offset> IntoIterator for &'b NestedSliceMut<'_, T, O> {
    type Item = &'b [T];
    type IntoIter = NestedIter<'b, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.groups()
    }
}

impl<'b, T, O: Offset> IntoIterator for &'b mut NestedSliceMut<'_, T, O> {
    type Item = &'b mut [T];
    type IntoIter = NestedIterMut<'b, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.groups_mut()
    }
}

impl<T, I: SliceIndex<[T]>, O: Offset> Index<I> for NestedSliceMut<'_, T, O> {
    type Output = I::Output;
    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        &self.values[index]
    }
}

impl<T, I: SliceIndex<[T]>, O: Offset> IndexMut<I> for NestedSliceMut<'_, T, O> {
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        &mut self.values[index]
    }
}

impl<T, O: Offset> AsRef<[T]> for NestedSliceMut<'_, T, O> {
    fn as_ref(&self) -> &[T] {
        self.values
    }
}

impl<T, O: Offset> AsMut<[T]> for NestedSliceMut<'_, T, O> {
    fn as_mut(&mut self) -> &mut [T] {
        &mut *self.values
    }
}

impl<'a, T, O: Offset> From<&'a mut NestedSliceMut<'_, T, O>> for NestedSliceMut<'a, T, O> {
    #[inline]
    fn from(nested: &'a mut NestedSliceMut<'_, T, O>) -> Self {
        nested.reborrow()
    }
}
