use crate::{
    Nested, NestedConstructor, NestedIter, NestedIterMut, NestedMut, NestedPush, NestedSliceMut,
};
use core::ops::Index;
use smallvec::SmallVec;
use std::fmt::{Debug, Display};
use std::ops::IndexMut;

/// An owned, growable container for groups of elements.
///
/// [`NestedVec`] stores multiple groups of elements efficiently by keeping all
/// elements in a single contiguous buffer, with a separate index array tracking
/// where each group begins and ends. This avoids per-group allocations while
/// still providing slice-based access to individual groups.
#[derive(Clone, PartialEq, Eq)]
pub struct NestedVec<T, const N: usize, const M: usize = N> {
    pub(crate) starts: SmallVec<usize, M>,
    pub(crate) inner: SmallVec<T, N>,
}

impl<T, const N: usize, const M: usize> NestedVec<T, N, M> {
    #[inline]
    fn new() -> Self {
        Self {
            inner: SmallVec::new(),
            starts: SmallVec::new(),
        }
    }

    pub fn from_groups<Group: IntoIterator<Item = T>, I: IntoIterator<Item = Group>>(
        iter: I,
    ) -> Self {
        let iter = iter.into_iter();
        let mut nested = match iter.size_hint() {
            (0, None) => Self::new(),
            (_, Some(l)) | (l, None) => Self::with_capacity(l),
        };

        for group in iter {
            nested.push(group);
        }

        nested
    }

    #[inline]
    /// Creates a `NestedVec` with the specified capacity for total elements.
    /// The `starts` array will have `capacity + 1` entries (one more than elements).
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: SmallVec::with_capacity(capacity),
            starts: SmallVec::with_capacity(capacity + 1),
        }
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }
}

impl<'a, T: Clone, const N: usize, const M: usize> NestedConstructor<'a, T> for NestedVec<T, N, M> {
    #[inline]
    fn new() -> Self {
        Self {
            inner: SmallVec::new(),
            starts: SmallVec::new(),
        }
    }
    #[inline]
    fn from_raw_parts(values: &'a [T], starts: &'a [usize]) -> Self {
        debug_assert!(
            if starts.is_empty() {
                values.is_empty()
            } else {
                starts.last().copied() == Some(values.len())
            },
            "Invalid parts for nested vec. Starts: {:?}, Values: {:?}",
            starts,
            values.len()
        );

        Self {
            inner: SmallVec::from(values),
            starts: SmallVec::from(starts),
        }
    }
}
impl<T, const N: usize, const M: usize> Index<usize> for NestedVec<T, N, M> {
    type Output = [T];

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("index out of bounds")
    }
}

impl<T, const N: usize, const M: usize> IndexMut<usize> for NestedVec<T, N, M> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).expect("index out of bounds")
    }
}

impl<T, const N: usize, const M: usize> AsRef<[T]> for NestedVec<T, N, M> {
    fn as_ref(&self) -> &[T] {
        &self.inner
    }
}

impl<T, const N: usize, const M: usize> Nested<T> for NestedVec<T, N, M> {
    fn as_inner(&self) -> &[T] {
        &self.inner
    }

    fn as_indexes(&self) -> &[usize] {
        &self.starts
    }
}

impl<T, const N: usize, const M: usize> NestedMut<T> for NestedVec<T, N, M> {
    fn as_inner_mut(&mut self) -> &mut [T] {
        &mut self.inner
    }

    fn as_indexes_mut(&mut self) -> &mut [usize] {
        &mut self.starts
    }

    fn as_nested_slice_mut(&mut self) -> NestedSliceMut<'_, T> {
        NestedSliceMut::from_raw(&mut self.inner, &mut self.starts)
    }
}

impl<T, const N: usize, const M: usize> NestedPush<T> for NestedVec<T, N, M> {
    #[inline]
    fn push(&mut self, items: impl IntoIterator<Item = T>) {
        if self.starts.is_empty() {
            self.starts.push(0);
        }
        self.inner.extend(items);
        self.starts.push(self.inner.len());
    }

    #[inline]
    fn push_one(&mut self, val: T) {
        if self.starts.is_empty() {
            self.starts.push(0);
        }
        self.inner.push(val);
        self.starts.push(self.inner.len());
    }

    fn extend(&mut self, iter: impl IntoIterator<Item = T>) {
        if self.starts.is_empty() {
            self.starts.push(0);
        }

        self.inner.extend(iter);

        if self.starts.len() == 1 {
            self.starts.push(self.inner.len());
        } else {
            *self.starts.last_mut().unwrap() = self.inner.len();
        }
    }
    fn extend_one(&mut self, item: T) {
        if self.starts.is_empty() {
            self.starts.push(0);
        }

        self.inner.push(item);

        if self.starts.len() == 1 {
            self.starts.push(self.inner.len());
        } else {
            *self.starts.last_mut().unwrap() = self.inner.len();
        }
    }

    fn truncate(&mut self, len: usize) {
        if len >= self.len() {
            return;
        }
        if len == 0 {
            return self.clear();
        }
        self.inner.truncate(self.starts[len]);
        self.starts.truncate(len + 1);
    }

    #[inline]
    fn clear(&mut self) {
        self.inner.clear();
        self.starts.clear();
    }
}

impl<'a, T, const N: usize, const M: usize> IntoIterator for &'a NestedVec<T, N, M> {
    type Item = &'a [T];
    type IntoIter = NestedIter<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T, const N: usize, const M: usize> IntoIterator for &'a mut NestedVec<T, N, M> {
    type Item = &'a mut [T];
    type IntoIter = NestedIterMut<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

// impl<T: Clone, Group: IntoIterator<Item = T>, const N: usize, const M: usize> FromIterator<Group>
//     for NestedVec<T, N, M>
// {
//     #[inline]
//     fn from_iter<I: IntoIterator<Item = Group>>(iter: I) -> Self {
//         let iter = iter.into_iter();
//         let mut nested = match iter.size_hint() {
//             (0, None) => Self::new(),
//             (_, Some(l)) | (l, None) => Self::with_capacity(l),
//         };
//
//         for group in iter {
//             nested.push(group);
//         }
//
//         nested
//     }
// }

impl<T, const N: usize, const M: usize> FromIterator<T> for NestedVec<T, N, M> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut nested = match iter.size_hint() {
            (0, None) => Self::new(),
            (_, Some(l)) | (l, None) => Self::with_capacity(l),
        };

        for item in iter {
            nested.push_one(item);
        }

        nested
    }
}
impl<T, const N: usize, const M: usize> Default for NestedVec<T, N, M> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Debug, const N: usize, const M: usize> Debug for NestedVec<T, N, M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.as_nested_slice(), f)
    }
}

impl<T: Debug, const N: usize, const M: usize> Display for NestedVec<T, N, M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}
