use crate::{
    Nested, NestedArray, NestedFixedMut, NestedFrom, NestedInfallibleMut, NestedIter,
    NestedIterMut, NestedSliceMut, NestedVariableMut, Offset,
};
use core::convert::Infallible;
use core::ops::{Index, IndexMut};
use smallvec::SmallVec;
use std::fmt::{Debug, Display};
use std::slice::SliceIndex;

/// An owned, growable container for groups of elements.
///
/// [`NestedVec`] stores multiple groups of elements efficiently by keeping all
/// elements in a single contiguous buffer, with a separate index array tracking
/// where each group begins and ends. This avoids per-group allocations while
/// still providing slice-based access to individual groups.
///
/// `N` is the inline capacity for values, `M` the inline capacity for start
/// indices, `O` the offset type the starts are stored as (default `usize`;
/// see [`Offset`] for when to narrow it).
#[derive(Clone, PartialEq, Eq)]
pub struct NestedVec<T, const N: usize, const M: usize = N, O: Offset = usize> {
    pub(crate) starts: SmallVec<O, M>,
    pub(crate) values: SmallVec<T, N>,
}

impl<T, const N: usize, const M: usize, O: Offset> NestedVec<T, N, M, O> {
    /// Creates a new, empty nested vector.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            values: SmallVec::new(),
            starts: SmallVec::new(),
        }
    }

    #[inline]
    #[must_use]
    pub fn from_arrays<const A: usize, const B: usize>(values: [T; A], starts: [O; B]) -> Self {
        Self {
            values: SmallVec::from_buf(values),
            starts: SmallVec::from_buf(starts),
        }
    }

    #[inline]
    #[must_use]
    pub fn from_array<const A: usize, const B: usize>(array: NestedArray<T, A, B, O>) -> Self
    where
        T: Default,
    {
        Self::from_arrays(array.values.into_inner(), array.starts.into_inner())
    }

    /// Creates a `NestedVec` with the specified capacity for total elements.
    /// The `starts` array will have `capacity + 1` entries (one more than elements).
    #[inline]
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            values: SmallVec::with_capacity(capacity),
            starts: SmallVec::with_capacity(capacity + 1),
        }
    }

    /// Creates a `NestedArray` from an iterator of groups.
    pub fn from_groups<U: Into<T>, Group: IntoIterator<Item = U>, I: IntoIterator<Item = Group>>(
        iter: I,
    ) -> Self {
        let iter = iter.into_iter();
        let mut nested = match iter.size_hint() {
            (0, None) => Self::new(),
            (_, Some(l)) | (l, None) => Self::with_capacity(l),
        };

        for group in iter {
            nested.push_group(group);
        }

        nested
    }
}

impl<'a, T: Copy, const N: usize, const M: usize, O: Offset + 'a> NestedFrom<'a, T, O>
    for NestedVec<T, N, M, O>
{
    #[inline]
    fn from_raw_parts(values: &[T], starts: &[O]) -> Self {
        debug_assert!(
            if starts.is_empty() {
                values.is_empty()
            } else {
                starts.last().map(|s| s.to_usize()) == Some(values.len())
            },
            "Invalid parts for nested vec. Starts: {:?}, Values: {:?}",
            starts,
            values.len()
        );
        Self {
            values: SmallVec::from_slice_copy(values),
            starts: SmallVec::from_slice_copy(starts),
        }
    }
}

impl<T, const N: usize, const M: usize, O: Offset> Nested<T, O> for NestedVec<T, N, M, O> {
    #[inline]
    fn values(&self) -> &[T] {
        &self.values
    }

    #[inline]
    fn starts(&self) -> &[O] {
        &self.starts
    }
}

impl<T, const N: usize, const M: usize, O: Offset> NestedFixedMut<T, O> for NestedVec<T, N, M, O> {
    #[inline]
    fn values_mut(&mut self) -> &mut [T] {
        &mut self.values
    }

    #[inline]
    fn borrow_mut(&mut self) -> NestedSliceMut<'_, T, O> {
        NestedSliceMut::from_raw(&mut self.values, &mut self.starts)
    }
}

impl<T, const N: usize, const M: usize, O: Offset> NestedVariableMut<T, O>
    for NestedVec<T, N, M, O>
{
    type Error = Infallible;

    #[inline]
    fn try_push<U: Into<T>>(&mut self, val: U) -> Result<(), Infallible> {
        if self.starts.is_empty() {
            self.starts.push(O::from_usize(0));
        }
        self.values.push(val.into());
        self.starts.push(O::from_usize(self.values.len()));
        Ok(())
    }

    #[inline]
    fn try_push_group<U: Into<T>>(
        &mut self,
        items: impl IntoIterator<Item = U>,
    ) -> Result<(), Infallible> {
        if self.starts.is_empty() {
            self.starts.push(O::from_usize(0));
        }
        self.values.extend(items.into_iter().map(Into::into));
        self.starts.push(O::from_usize(self.values.len()));
        Ok(())
    }

    #[inline]
    fn try_extend<U: Into<T>>(&mut self, val: U) -> Result<(), Infallible> {
        if self.starts.is_empty() {
            self.starts.push(O::from_usize(0));
        }
        self.values.push(val.into());

        if self.starts.len() == 1 {
            self.starts.push(O::from_usize(self.values.len()));
        } else {
            *self.starts.last_mut().unwrap() = O::from_usize(self.values.len());
        }
        Ok(())
    }

    #[inline]
    fn try_extend_group<U: Into<T>>(
        &mut self,
        items: impl IntoIterator<Item = U>,
    ) -> Result<(), Infallible> {
        if self.starts.is_empty() {
            self.starts.push(O::from_usize(0));
        }
        self.values.extend(items.into_iter().map(Into::into));

        if self.starts.len() == 1 {
            self.starts.push(O::from_usize(self.values.len()));
        } else {
            *self.starts.last_mut().unwrap() = O::from_usize(self.values.len());
        }
        Ok(())
    }

    fn try_separate(&mut self) -> Result<(), Self::Error> {
        if self.starts.is_empty() {
            self.starts.push(O::from_usize(0));
        }
        self.starts.push(O::from_usize(self.values.len()));
        Ok(())
    }

    fn truncate(&mut self, len: usize) {
        if len >= self.values.len() {
            return;
        }
        if len == 0 {
            return self.clear();
        }
        self.values.truncate(len);
        while self
            .starts
            .last()
            .is_some_and(|&start| start.to_usize() > len)
        {
            self.starts.pop();
        }
        if self.starts.last().map(|s| s.to_usize()) != Some(len) {
            self.starts.push(O::from_usize(len));
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.values.clear();
        self.starts.clear();
    }

    #[inline]
    fn capacity(&self) -> usize {
        self.values.capacity()
    }
}

impl<T, I: SliceIndex<[T]>, const N: usize, const M: usize, O: Offset> Index<I>
    for NestedVec<T, N, M, O>
{
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        self.values().index(index)
    }
}

impl<T, I: SliceIndex<[T]>, const N: usize, const M: usize, O: Offset> IndexMut<I>
    for NestedVec<T, N, M, O>
{
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        self.values_mut().index_mut(index)
    }
}

impl<T, const N: usize, const M: usize, O: Offset> AsRef<[T]> for NestedVec<T, N, M, O> {
    fn as_ref(&self) -> &[T] {
        self.values()
    }
}

impl<'a, T, const N: usize, const M: usize, O: Offset> IntoIterator for &'a NestedVec<T, N, M, O> {
    type Item = &'a [T];
    type IntoIter = NestedIter<'a, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.groups()
    }
}

impl<'a, T, const N: usize, const M: usize, O: Offset> IntoIterator
    for &'a mut NestedVec<T, N, M, O>
{
    type Item = &'a mut [T];
    type IntoIter = NestedIterMut<'a, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.groups_mut()
    }
}

impl<T: Debug, const N: usize, const M: usize, O: Offset> Debug for NestedVec<T, N, M, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.borrow(), f)
    }
}

impl<T: Debug, const N: usize, const M: usize, O: Offset> Display for NestedVec<T, N, M, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}

impl<T, const N: usize, const M: usize, O: Offset> Default for NestedVec<T, N, M, O> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

/// Each value becomes its own single-element group.
impl<T, U: Into<T>, const N: usize, const M: usize, O: Offset> FromIterator<U>
    for NestedVec<T, N, M, O>
{
    #[inline]
    fn from_iter<I: IntoIterator<Item = U>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut nested = match iter.size_hint() {
            (0, None) => Self::new(),
            (_, Some(l)) | (l, None) => Self::with_capacity(l),
        };

        for value in iter {
            nested.push(value);
        }

        nested
    }
}

impl<T: Clone, const N: usize, const M: usize> From<&[T]> for NestedVec<T, N, M> {
    #[inline]
    fn from(value: &[T]) -> Self {
        Self::from_iter(value.iter().cloned())
    }
}
