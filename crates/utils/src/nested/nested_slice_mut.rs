use crate::{Nested, NestedIter, NestedIterMut, NestedMut};
use core::ops::{Index, IndexMut};
use std::fmt::{Debug, Display};

/// A mutable borrowed view into a nested collection.
///
/// [`NestedSliceMut`] stores multiple groups of elements efficiently by keeping all
/// elements in a single contiguous buffer, with a separate index array tracking
/// where each group begins and ends. This avoids per-group allocations while
/// still providing slice-based access to individual groups.
///
/// Elements can be mutated in place, but the view borrows fixed-length slices,
/// so groups can neither be added nor removed: it implements [`NestedMut`] but
/// not [`NestedGrow`](crate::NestedPush).
pub struct NestedSliceMut<'a, T> {
    pub(super) values: &'a mut [T],
    pub(super) starts: &'a mut [usize],
}

/// Compares group-wise, like [`NestedSlice`](crate::NestedSlice).
impl<'a, 'b, T: PartialEq> PartialEq<NestedSliceMut<'b, T>> for NestedSliceMut<'a, T> {
    fn eq(&self, other: &NestedSliceMut<'b, T>) -> bool {
        self.as_nested_slice() == other.as_nested_slice()
    }
}

impl<'a, T: Eq> Eq for NestedSliceMut<'a, T> {}

impl<'a, T> NestedSliceMut<'a, T> {
    #[inline]
    pub fn from_raw(values: &'a mut [T], starts: &'a mut [usize]) -> Self {
        debug_assert!(
            if starts.is_empty() {
                values.is_empty()
            } else {
                starts.last().copied() == Some(values.len())
            },
            "Invalid parts for nested slice. Starts: {:?}, Values: {:?}",
            starts,
            values.len()
        );
        Self { starts, values }
    }

    /// Reborrows the view, yielding a new [`NestedSliceMut`] with a shorter lifetime.
    #[inline]
    pub fn reborrow(&mut self) -> NestedSliceMut<'_, T> {
        NestedSliceMut {
            values: &mut *self.values,
            starts: &mut *self.starts,
        }
    }
}

impl<'a, T> Nested<T> for NestedSliceMut<'a, T> {
    fn as_inner(&self) -> &[T] {
        self.values
    }

    fn as_indexes(&self) -> &[usize] {
        self.starts
    }
}

impl<'a, T> NestedMut<T> for NestedSliceMut<'a, T> {
    fn as_inner_mut(&mut self) -> &mut [T] {
        &mut *self.values
    }

    fn as_indexes_mut(&mut self) -> &mut [usize] {
        &mut *self.starts
    }

    fn as_nested_slice_mut(&mut self) -> NestedSliceMut<'_, T> {
        self.reborrow()
    }
}

impl<'a, T> Default for NestedSliceMut<'a, T> {
    #[inline]
    fn default() -> Self {
        Self {
            values: &mut [],
            starts: &mut [],
        }
    }
}

impl<'a, T: Debug> Debug for NestedSliceMut<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.as_nested_slice(), f)
    }
}

impl<'a, T: Debug> Display for NestedSliceMut<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}

/// Consumes the view, yielding mutable group slices that live for the view's
/// full lifetime `'a`.
impl<'a, T> IntoIterator for NestedSliceMut<'a, T> {
    type Item = &'a mut [T];
    type IntoIter = NestedIterMut<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        NestedIterMut::from_parts(self.starts, self.values)
    }
}

impl<'a, 'b, T> IntoIterator for &'b NestedSliceMut<'a, T> {
    type Item = &'b [T];
    type IntoIter = NestedIter<'b, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, 'b, T> IntoIterator for &'b mut NestedSliceMut<'a, T> {
    type Item = &'b mut [T];
    type IntoIter = NestedIterMut<'b, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<'a, T> Index<usize> for NestedSliceMut<'a, T> {
    type Output = [T];
    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("index out of bounds")
    }
}

impl<'a, T> IndexMut<usize> for NestedSliceMut<'a, T> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).expect("index out of bounds")
    }
}

impl<'a, T> AsRef<[T]> for NestedSliceMut<'a, T> {
    fn as_ref(&self) -> &[T] {
        self.values
    }
}

impl<'a, T> AsMut<[T]> for NestedSliceMut<'a, T> {
    fn as_mut(&mut self) -> &mut [T] {
        &mut *self.values
    }
}

impl<'a, T> From<&'a mut NestedSliceMut<'_, T>> for NestedSliceMut<'a, T> {
    #[inline]
    fn from(nested: &'a mut NestedSliceMut<'_, T>) -> Self {
        nested.reborrow()
    }
}
