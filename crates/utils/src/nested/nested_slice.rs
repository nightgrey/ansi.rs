use crate::{Nested, NestedIter};
use core::ops::Index;
use std::fmt::{Debug, Display};

/// A borrowed view into a nested collection.
///
/// [`NestedSlice`] stores multiple groups of elements efficiently by keeping all
/// elements in a single contiguous buffer, with a separate index array tracking
/// where each group begins and ends. This avoids per-group allocations while
/// still providing slice-based access to individual groups.
#[derive(Clone)]
pub struct NestedSlice<'a, T> {
    pub(super) values: &'a [T],
    pub(super) starts: &'a [usize],
}

/// Compares group-wise, so views with different start offsets (e.g. a
/// mid-collection subview from range indexing) still compare equal when
/// their groups are equal.
impl<'a, 'b, T: PartialEq> PartialEq<NestedSlice<'b, T>> for NestedSlice<'a, T> {
    fn eq(&self, other: &NestedSlice<'b, T>) -> bool {
        self.iter().eq(other.iter())
    }
}

impl<'a, T: Eq> Eq for NestedSlice<'a, T> {}

impl<'a, T> NestedSlice<'a, T> {
    #[inline]
    pub fn from_nested(nested: &'a impl Nested<T>) -> Self {
        Self::from_raw(nested.as_inner(), nested.as_indexes())
    }

    #[inline]
    pub fn from_raw(values: &'a [T], starts: &'a [usize]) -> Self {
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
}

impl<'a, T> Nested<T> for NestedSlice<'a, T> {
    fn as_inner(&self) -> &[T] {
        self.values
    }

    fn as_indexes(&self) -> &[usize] {
        self.starts
    }
}

impl<'a, T> Default for NestedSlice<'a, T> {
    #[inline]
    fn default() -> Self {
        Self {
            values: &[],
            starts: &[],
        }
    }
}

impl<'a, T: Debug> Debug for NestedSlice<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_list();
        for group in self.iter() {
            debug.entry(&std::fmt::from_fn(|f| {
                f.debug_list().entries(group).finish()
            }));
        }
        debug.finish()
    }
}

impl<'a, T: Debug> Display for NestedSlice<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}

impl<'a, T> IntoIterator for NestedSlice<'a, T> {
    type Item = &'a [T];
    type IntoIter = NestedIter<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        NestedIter::new(self)
    }
}

impl<'a, 'b, T> IntoIterator for &'b NestedSlice<'a, T> {
    type Item = &'b [T];
    type IntoIter = NestedIter<'b, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> Index<usize> for NestedSlice<'a, T> {
    type Output = [T];
    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("index out of bounds")
    }
}

impl<'a, T> AsRef<[T]> for NestedSlice<'a, T> {
    fn as_ref(&self) -> &[T] {
        self.values
    }
}

impl<'a, T, N: Nested<T>> From<&'a N> for NestedSlice<'a, T> {
    #[inline]
    fn from(nested: &'a N) -> Self {
        Self::from_nested(nested)
    }
}
