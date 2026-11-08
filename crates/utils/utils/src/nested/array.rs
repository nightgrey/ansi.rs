use crate::nested::error::NestedError;
use crate::{
    Nested, NestedFixedMut, NestedIter, NestedIterMut, NestedSliceMut, NestedVariableMut, Offset,
};
use core::ops::{Index, IndexMut};
use std::fmt::{Debug, Display};
use std::slice::SliceIndex;
use tinyvec::ArrayVec;

/// Stack-allocated nested buffer optimized for ANSI escape sequences.
///
/// `N` = max total values across all groups.
/// `M` = max entries of the `starts` array (one more than the group count).
///
/// Growth is fallible only ([`NestedVariableMut`] with `Error =`[`NestedError`]):
/// overflow surfaces at the call site instead of panicking. On error, a
/// partially-written group may remain (the multi-item `try_push_group` /
/// `try_extend_group` write as they iterate).
pub struct NestedArray<T, const N: usize, const M: usize = N, O: Offset = usize> {
    pub(crate) values: ArrayVec<[T; N]>,
    pub(crate) starts: ArrayVec<[O; M]>,
}

impl<T: Default, const N: usize, const M: usize, O: Offset> NestedArray<T, N, M, O> {
    /// Creates a new, empty nested array.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            values: ArrayVec::new(),
            starts: ArrayVec::new(),
        }
    }

    pub fn from_groups<U: Into<T>, Group: IntoIterator<Item = U>, I: IntoIterator<Item = Group>>(
        iter: I,
    ) -> Self {
        let iter = iter.into_iter();
        let mut nested = Self::new();

        for group in iter {
            nested.try_push_group(group).expect("overflow");
        }

        nested
    }
}

impl<T, const N: usize, const M: usize, O: Offset> NestedArray<T, N, M, O> {
    /// How many additional `starts` entries the next growth needs:
    /// the implicit leading 0 plus (for a new group) its end index.
    #[inline]
    fn starts_needed(&self, new_group: bool) -> usize {
        match (self.starts.len(), new_group) {
            (0, _) => 2,
            (_, true) | (1, _) => 1,
            _ => 0,
        }
    }
}

impl<T: Default, const N: usize, const M: usize, O: Offset> Nested<T, O>
    for NestedArray<T, N, M, O>
{
    #[inline]
    fn values(&self) -> &[T] {
        &self.values
    }

    #[inline]
    fn starts(&self) -> &[O] {
        &self.starts
    }
}

impl<T: Default, const N: usize, const M: usize, O: Offset> NestedFixedMut<T, O>
    for NestedArray<T, N, M, O>
{
    #[inline]
    fn values_mut(&mut self) -> &mut [T] {
        &mut self.values
    }

    #[inline]
    fn borrow_mut(&mut self) -> NestedSliceMut<'_, T, O> {
        NestedSliceMut::from_raw(&mut self.values, &mut self.starts)
    }
}

impl<T: Default, const N: usize, const M: usize, O: Offset> NestedVariableMut<T, O>
    for NestedArray<T, N, M, O>
{
    type Error = NestedError;

    #[inline]
    fn try_push<U: Into<T>>(&mut self, val: U) -> Result<(), NestedError> {
        if self.values.len() >= N || self.starts.len() + self.starts_needed(true) > M {
            return Err(NestedError::Overflow);
        }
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
    ) -> Result<(), NestedError> {
        if self.starts.len() + self.starts_needed(true) > M {
            return Err(NestedError::Overflow);
        }
        if self.starts.is_empty() {
            self.starts.push(O::from_usize(0));
        }
        self.starts.push(O::from_usize(self.values.len()));
        for item in items {
            if self.values.len() >= N {
                return Err(NestedError::Overflow);
            }
            self.values.push(item.into());
            *self.starts.last_mut().unwrap() = O::from_usize(self.values.len());
        }
        Ok(())
    }

    #[inline]
    fn try_extend<U: Into<T>>(&mut self, val: U) -> Result<(), NestedError> {
        if self.values.len() >= N || self.starts.len() + self.starts_needed(false) > M {
            return Err(NestedError::Overflow);
        }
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
    ) -> Result<(), NestedError> {
        if self.starts.len() + self.starts_needed(false) > M {
            return Err(NestedError::Overflow);
        }
        if self.starts.is_empty() {
            self.starts.push(O::from_usize(0));
        }
        if self.starts.len() == 1 {
            self.starts.push(O::from_usize(self.values.len()));
        }
        for item in items {
            if self.values.len() >= N {
                return Err(NestedError::Overflow);
            }
            self.values.push(item.into());
            *self.starts.last_mut().unwrap() = O::from_usize(self.values.len());
        }
        Ok(())
    }

    fn try_separate(&mut self) -> Result<(), Self::Error> {
        if self.values.len() >= N || self.starts.len() + self.starts_needed(true) > M {
            return Err(NestedError::Overflow);
        }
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
        N
    }
}

impl<T: Default + Clone, const N: usize, const M: usize, O: Offset> Clone
    for NestedArray<T, N, M, O>
{
    #[inline]
    fn clone(&self) -> Self {
        Self {
            values: self.values.clone(),
            starts: self.starts,
        }
    }
}

impl<T: Default + Copy, const N: usize, const M: usize, O: Offset> Copy
    for NestedArray<T, N, M, O>
{
}

impl<T: Default + PartialEq, const N: usize, const M: usize, O: Offset> PartialEq
    for NestedArray<T, N, M, O>
{
    fn eq(&self, other: &Self) -> bool {
        self.values.eq(&other.values) && self.starts.eq(&other.starts)
    }
}

impl<T: Default + Eq, const N: usize, const M: usize, O: Offset> Eq for NestedArray<T, N, M, O> {}
impl<T: Default, I: SliceIndex<[T]>, const N: usize, const M: usize> Index<I>
    for NestedArray<T, N, M>
{
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        self.values().index(index)
    }
}

impl<T: Default, I: SliceIndex<[T]>, const N: usize, const M: usize> IndexMut<I>
    for NestedArray<T, N, M>
{
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        self.values_mut().index_mut(index)
    }
}

impl<T: Default, const N: usize, const M: usize, O: Offset> AsRef<[T]> for NestedArray<T, N, M, O> {
    fn as_ref(&self) -> &[T] {
        self.values()
    }
}

impl<'a, T: Default, const N: usize, const M: usize, O: Offset> IntoIterator
    for &'a NestedArray<T, N, M, O>
{
    type Item = &'a [T];
    type IntoIter = NestedIter<'a, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.groups()
    }
}

impl<'a, T: Default, const N: usize, const M: usize, O: Offset> IntoIterator
    for &'a mut NestedArray<T, N, M, O>
{
    type Item = &'a mut [T];
    type IntoIter = NestedIterMut<'a, T, O>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.groups_mut()
    }
}

impl<T: Default + Debug, const N: usize, const M: usize, O: Offset> Debug
    for NestedArray<T, N, M, O>
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.borrow(), f)
    }
}

impl<T: Default + Debug, const N: usize, const M: usize, O: Offset> Display
    for NestedArray<T, N, M, O>
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}

impl<T: Default, const N: usize, const M: usize, O: Offset> Default for NestedArray<T, N, M, O> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

/// Each value becomes its own single-element group.
impl<T: Default, const N: usize, const M: usize> FromIterator<T> for NestedArray<T, N, M> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut nested = Self::new();

        for value in iter {
            nested.try_push(value).expect("overflow");
        }

        nested
    }
}

impl<T: Default + Clone, const N: usize, const M: usize> From<&[T]> for NestedArray<T, N, M> {
    #[inline]
    fn from(value: &[T]) -> Self {
        Self::from_iter(value.iter().cloned())
    }
}
#[cfg(test)]
mod tests {
    use super::super::NestedSlice;
    use super::*;
    use crate::NestedFrom;

    const N: usize = 8;
    const M: usize = 8;

    #[test]
    fn test_try_push_creates_single_value_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push(42u8).unwrap();
        assert_eq!(p.count(), 1);
        assert_eq!(p.group(0), Some(&[42u8] as &[u8]));
        assert_eq!(p.values(), &[42]);
    }

    #[test]
    fn test_try_extend_appends_to_last_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push(1u8).unwrap();
        p.try_extend(2u8).unwrap();
        assert_eq!(p.count(), 1);
        assert_eq!(p.group(0), Some(&[1u8, 2] as &[u8]));
        assert_eq!(p.values(), &[1, 2]);
    }

    #[test]
    fn test_try_extend_on_empty_starts_new_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_extend(99u8).unwrap();
        assert_eq!(p.count(), 1);
        assert_eq!(p.group(0), Some(&[99u8] as &[u8]));
    }

    #[test]
    fn test_try_push_group_adds_new_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push_group([1u8, 2]).unwrap();
        p.try_push_group([3u8, 4, 5]).unwrap();
        assert_eq!(p.count(), 2);
        assert_eq!(p.group(0), Some(&[1u8, 2] as &[u8]));
        assert_eq!(p.group(1), Some(&[3u8, 4, 5] as &[u8]));
        assert_eq!(p.values(), &[1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_try_extend_group_appends_to_last_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push_group([1u8, 2]).unwrap();
        p.try_extend_group([3u8, 4]).unwrap();
        assert_eq!(p.count(), 1);
        assert_eq!(p.group(0), Some(&[1u8, 2, 3, 4] as &[u8]));
    }

    #[test]
    fn test_overflow_is_an_error() {
        let mut p: NestedArray<u8, 2, M> = NestedArray::new();
        p.try_push(1u8).unwrap();
        p.try_push(2u8).unwrap();
        assert!(p.try_push(3u8).is_err());
        assert!(p.try_extend(3u8).is_err());
        assert_eq!(p.values(), &[1, 2]);
    }

    #[test]
    fn test_get_out_of_bounds() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push(1u8).unwrap();
        assert!(p.group(0).is_some());
        assert!(p.group(1).is_none());
    }

    #[test]
    fn test_clear() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push_group([1u8, 2, 3]).unwrap();
        p.clear();
        assert_eq!(p.count(), 0);
        assert_eq!(p.values(), &[]);
    }

    #[test]
    fn test_roundtrip_through_slice() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push_group([10u8, 20]).unwrap();
        p.try_push_group([30u8]).unwrap();
        let ps = NestedSlice::from_nested(&p);
        assert_eq!(ps.count(), 2);
        assert_eq!(ps.group(0), Some(&[10u8, 20] as &[u8]));
        assert_eq!(ps.group(1), Some(&[30u8] as &[u8]));
    }

    #[test]
    fn test_element_index_mut() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.try_push_group([1u8, 2, 3]).unwrap();
        p[1] = 99;
        assert_eq!(p.group(0), Some(&[1u8, 99, 3] as &[u8]));
    }
}
