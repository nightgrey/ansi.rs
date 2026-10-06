use crate::{Nested, NestedFrom, NestedIter, Offset};
use core::ops::Index;
use std::fmt::{Debug, Display};
use std::slice::SliceIndex;

/// A borrowed view into a nested collection.
///
/// [`NestedSlice`] stores multiple groups of elements efficiently by keeping all
/// elements in a single contiguous buffer, with a separate index array tracking
/// where each group begins and ends. This avoids per-group allocations while
/// still providing slice-based access to individual groups.
#[derive(Clone, Copy)]
pub struct NestedSlice<'a, T, O: Offset = usize> {
    pub(super) values: &'a [T],
    pub(super) starts: &'a [O],
}

impl<'a, T, O: Offset> NestedSlice<'a, T, O> {
    /// The flat values buffer, with the view's full lifetime (the trait's
    /// [`values`](Nested::values) reborrows from `&self` instead).
    #[inline]
    #[must_use]
    pub fn into_values(self) -> &'a [T] {
        self.values
    }

    /// The starts array, with the view's full lifetime.
    #[inline]
    #[must_use]
    pub fn into_starts(self) -> &'a [O] {
        self.starts
    }
}

impl<T, O: Offset> Nested<T, O> for NestedSlice<'_, T, O> {
    #[inline]
    fn values(&self) -> &[T] {
        self.values
    }

    #[inline]
    fn starts(&self) -> &[O] {
        self.starts
    }
}

impl<'a, T, O: Offset> NestedFrom<'a, T, O> for NestedSlice<'a, T, O> {
    #[inline]
    fn from_raw_parts(values: &'a [T], starts: &'a [O]) -> Self {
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
}

impl<T, O: Offset> Default for NestedSlice<'_, T, O> {
    #[inline]
    fn default() -> Self {
        Self {
            values: &[],
            starts: &[],
        }
    }
}

impl<T: Debug, O: Offset> Debug for NestedSlice<'_, T, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_list();
        for group in self.groups() {
            debug.entry(&std::fmt::from_fn(|f| {
                f.debug_list().entries(group).finish()
            }));
        }
        debug.finish()
    }
}

impl<T: Debug, O: Offset> Display for NestedSlice<'_, T, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}

impl<'a, T, O: Offset> IntoIterator for NestedSlice<'a, T, O> {
    type Item = &'a [T];
    type IntoIter = NestedIter<'a, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        NestedIter::new(self)
    }
}

impl<'b, T, O: Offset> IntoIterator for &'b NestedSlice<'_, T, O> {
    type Item = &'b [T];
    type IntoIter = NestedIter<'b, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.groups()
    }
}

impl<T, I: SliceIndex<[T]>, O: Offset> Index<I> for NestedSlice<'_, T, O> {
    type Output = I::Output;
    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        &self.values[index]
    }
}

impl<T, O: Offset> AsRef<[T]> for NestedSlice<'_, T, O> {
    fn as_ref(&self) -> &[T] {
        self.values
    }
}

impl<'a, T, O: Offset, N: Nested<T, O>> From<&'a N> for NestedSlice<'a, T, O> {
    #[inline]
    fn from(nested: &'a N) -> Self {
        Self::from_nested(nested)
    }
}

/// Compares group-wise, so views with different start offsets (e.g. a
/// mid-collection subview from range indexing) still compare equal when
/// their groups are equal.
impl<'b, T: PartialEq, O: Offset> PartialEq<NestedSlice<'b, T, O>> for NestedSlice<'_, T, O> {
    fn eq(&self, other: &NestedSlice<'b, T, O>) -> bool {
        self.groups().eq(other.groups())
    }
}

impl<T: Eq, O: Offset> Eq for NestedSlice<'_, T, O> {}
