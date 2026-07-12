use crate::nested::error::NestedError;
use crate::{Nested, NestedConstructor, NestedIter, NestedIterMut, NestedMut, NestedPush, NestedSliceMut, NestedVec, TryNestedMut};
use core::ops::Index;
use std::fmt::{Debug, Display};
use std::ops::IndexMut;
use tinyvec::ArrayVec;

/// Stack-allocated nested parameter buffer optimized for ANSI escape sequences.
/// `N` = max total values across all groups
/// `M` = max number of groups
#[derive(Clone, Copy)]
pub struct NestedArray<T: Default, const N: usize, const M: usize = N> {
    inner: ArrayVec<[T; N]>,
    starts: ArrayVec<[usize; M]>,
}
impl<T: Default + Copy, const N: usize, const M: usize> NestedArray<T, N, M>
{
    #[inline]
    pub fn capacity(&self) -> usize {
        N
    }

    pub fn from_groups<Group: IntoIterator<Item = T>, I: IntoIterator<Item = Group>>(
        iter: I,
    ) -> Self where T: Default + Copy {
        let iter = iter.into_iter();
        let mut nested = Self::new();

        for group in iter {
            nested.push(group);
        }

        nested
    }

}
impl<T: Default + Copy, const N: usize, const M: usize> NestedConstructor<'_, T>
    for NestedArray<T, N, M>
{
    #[inline]
    fn new() -> Self {
        Self {
            inner: ArrayVec::new(),
            starts: ArrayVec::new(),
        }
    }

    #[inline]
    fn from_raw_parts(values: &[T], starts: &[usize]) -> Self {
        debug_assert!(
            if starts.is_empty() {
                values.is_empty()
            } else {
                starts.last().copied() == Some(values.len())
            },
            "Invalid parts for nested array. Starts: {:?}, Values: {:?}",
            starts,
            values.len()
        );

        let mut inner_array = ArrayVec::new();
        inner_array.copy_from_slice(values);

        let mut starts_array = ArrayVec::new();
        starts_array.copy_from_slice(starts);

        Self {
            inner: ArrayVec::from(inner_array),
            starts: ArrayVec::from(starts_array),
        }
    }
}

impl<T: Default, const N: usize, const M: usize> Nested<T> for NestedArray<T, N, M> {
    fn as_inner(&self) -> &[T] {
        &self.inner[..self.inner.len()]
    }

    fn as_indexes(&self) -> &[usize] {
        self.starts.as_ref()
    }
}

impl<T: Default, const N: usize, const M: usize> NestedMut<T> for NestedArray<T, N, M> {
    fn as_inner_mut(&mut self) -> &mut [T] {
        &mut self.inner
    }

    fn as_indexes_mut(&mut self) -> &mut [usize] {
        &mut self.starts
    }

    fn as_nested_slice_mut(&mut self) -> NestedSliceMut<'_, T> {
        NestedSliceMut::from_raw(
            &mut self.inner,
            &mut self.starts,
        )
    }
}

impl<T: Default, const N: usize, const M: usize> NestedPush<T> for NestedArray<T, N, M> {
    fn push(&mut self, items: impl IntoIterator<Item = T>) {
        self.try_push(items).expect("could not push items");
    }

    fn push_one(&mut self, val: T) {
        self.try_push_one(val).expect("could not push value");
    }

    fn extend(&mut self, items: impl IntoIterator<Item = T>) {
        self.try_extend(items).expect("could not extend values");
    }

    fn extend_one(&mut self, value: T) {
        self.try_extend_one(value).expect("could not extend value");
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

impl<'a, T: Default, const N: usize, const M: usize> IntoIterator for &'a NestedArray<T, N, M> {
    type Item = &'a [T];
    type IntoIter = NestedIter<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T: Default, const N: usize, const M: usize> IntoIterator for &'a mut NestedArray<T, N, M> {
    type Item = &'a mut [T];
    type IntoIter = NestedIterMut<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<T: Default, const N: usize, const M: usize> TryNestedMut<T> for NestedArray<T, N, M> {
    #[inline]
    fn try_push(&mut self, items: impl IntoIterator<Item = T>) -> Result<(), NestedError> {
        if self.inner.len() >= N || self.starts.len() >= M {
            return Err(NestedError::Overflow);
        }

        if self.starts.is_empty() {
            self.starts.push(0);
        }
        self.inner.extend(items);
        self.starts.push(self.inner.len());

        Ok(())
    }

    #[inline]
    fn try_push_one(&mut self, val: T) -> Result<(), NestedError> {
        if self.starts.len() + 1 >= M || self.inner.len() + 1 >= N {
            return Err(NestedError::Overflow);
        }

        if self.starts.is_empty() {
            self.starts.push(0);
        }

        self.inner.push(val);
        self.starts.push(self.inner.len());

        Ok(())
    }

    #[inline]
    fn try_extend<I: IntoIterator<Item = T>>(&mut self, items: I) -> Result<(), NestedError> {
        if self.starts.len() >= M || self.inner.len() >= N {
            return Err(NestedError::Overflow);
        }
        if self.starts.is_empty() {
            self.starts.push(0);
        }

        self.inner.extend(items);

        if self.starts.len() == 1 {
            self.starts.push(self.inner.len());
        } else {
            *self.starts.last_mut().unwrap() = self.inner.len();
        }
        Ok(())
    }

    #[inline]
    fn try_extend_one(&mut self, item: T) -> Result<(), NestedError> {
        if self.starts.len() + 1 >= M || self.inner.len() + 1 >= N {
            return Err(NestedError::Overflow);
        }
        if self.starts.is_empty() {
            self.starts.push(0);
        }

        self.inner.push(item);

        if self.starts.len() == 1 {
            self.starts.push(self.inner.len());
        } else {
            *self.starts.last_mut().unwrap() = self.inner.len();
        }

        Ok(())
    }
}

impl<T: Default, const N: usize, const M: usize> Default for NestedArray<T, N, M>
where
    T: Default + Copy,
{
    #[inline]
    fn default() -> Self {
        Self {
            inner: ArrayVec::default(),
            starts: ArrayVec::default(),
        }
    }
}

impl<T: Default, const N: usize, const M: usize> Index<usize> for NestedArray<T, N, M> {
    type Output = [T];
    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("index out of bounds")
    }
}

impl<T: Default, const N: usize, const M: usize> IndexMut<usize> for NestedArray<T, N, M> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).expect("index out of bounds")
    }
}

impl<T: Default, const N: usize, const M: usize> AsRef<[T]> for NestedArray<T, N, M> {
    fn as_ref(&self) -> &[T] {
        &self.inner
    }
}

impl<T: Default, const N: usize, const M: usize> AsMut<[T]> for NestedArray<T, N, M> {
    fn as_mut(&mut self) -> &mut [T] {
        &mut self.inner
    }
}

impl<T: Default + Debug, const N: usize, const M: usize> Debug for NestedArray<T, N, M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.as_nested_slice(), f)
    }
}

impl<T: Default +Debug, const N: usize, const M: usize> Display for NestedArray<T, N, M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(self, f)
    }
}


impl<T: Default + Copy, const N: usize, const M: usize> FromIterator<T> for NestedArray<T, N, M> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        
        let mut nested = Self::new();

        for item in iter {
            nested.push_one(item);
        }

        nested
    }
}
#[cfg(test)]
mod tests {
    use super::super::{NestedIter, NestedSlice};
    use super::*;

    const N: usize = 8;
    const M: usize = 8;

    #[test]
    fn test_push_one_creates_single_value_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.push_one(42);
        assert_eq!(p.starts.len().saturating_sub(1), 1);
        dbg!(&p.get(0));
        assert_eq!(&p[0], &[42]);
        assert_eq!(p.as_inner(), &[42]);
    }

    #[test]
    fn test_extend_one_appends_to_last_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.push_one(1);
        p.extend_one(2);
        assert_eq!(p.starts.len().saturating_sub(1), 1);
        assert_eq!(&p[0], &[1, 2]);
        assert_eq!(p.as_inner(), &[1, 2]);
        assert_eq!(
            NestedIter::from_parts(
                &p.starts,
                &p.inner,
                0,
                p.starts.len().saturating_sub(1)
            )
            .collect::<Vec<_>>(),
            vec![&[1u8, 2] as &[u8]]
        );
    }

    #[test]
    fn test_extend_one_on_empty_starts_new_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.extend_one(99);
        assert_eq!(p.starts.len().saturating_sub(1), 1);
        assert_eq!(&p[0], &[99]);
        assert_eq!(p.as_inner(), &[99]);
    }

    #[test]
    fn test_push_adds_new_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        let items = [1, 2];
        p.push(items);
        let items = [3, 4, 5];
        p.push(items);
        assert_eq!(p.starts.len().saturating_sub(1), 2);
        assert_eq!(&p[0], &[1, 2]);
        assert_eq!(&p[1], &[3, 4, 5]);
        assert_eq!(p.as_inner(), &[1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_extend_appends_to_last_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        let items = [1, 2];
        p.push(items);
        let items = [3, 4];
        p.try_extend(items).expect("could not extend values");
        assert_eq!(p.starts.len().saturating_sub(1), 1);
        assert_eq!(&p[0], &[1, 2, 3, 4]);
        assert_eq!(p.as_inner(), &[1, 2, 3, 4]);
    }

    #[test]
    fn test_extend_on_empty_starts_new_group() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        let items = [5, 6];
        p.try_extend(items).expect("could not extend values");
        assert_eq!(p.starts.len().saturating_sub(1), 1);
        assert_eq!(&p[0], &[5, 6]);
        assert_eq!(p.as_inner(), &[5, 6]);
    }

    #[test]
    fn test_multiple_groups_iter() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        let items = [1];
        p.push(items);
        let items = [2, 3];
        p.push(items);
        let items = [4];
        p.push(items);
        assert_eq!(p.starts.len().saturating_sub(1), 3);
        assert_eq!(
            NestedIter::from_parts(
                &p.starts[..p.starts.len()],
                &p.inner,
                0,
                p.starts.len().saturating_sub(1)
            )
            .collect::<Vec<_>>(),
            vec![&[1u8] as &[u8], &[2u8, 3], &[4u8]]
        );
    }

    #[test]
    fn test_get_out_of_bounds() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.push_one(1);
        assert!(p.get(0).is_some());
        assert!(p.get(1).is_none());
    }

    #[test]
    fn test_clear() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        let items = [1, 2, 3];
        p.push(items);
        p.inner.set_len(0);
        p.starts.set_len(0);
        assert_eq!(p.starts.len(), 0);
        assert_eq!(p.starts.len().saturating_sub(1), 0);
        assert_eq!(p.as_inner(), &[]);
    }

    #[test]
    fn test_first_last() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        assert!(p.get(0).is_none());
        assert!(
            p.get(p.starts.len().saturating_sub(1).saturating_sub(1))
                .is_none()
        );
        let items = [1];
        p.push(items);
        let items = [2];
        p.push(items);
        assert_eq!(p.get(0), Some(&[1u8] as &[u8]));
        assert_eq!(
            p.get(p.starts.len().saturating_sub(1).saturating_sub(1)),
            Some(&[2u8] as &[u8])
        );
    }

    #[test]
    fn test_as_params_roundtrip() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        p.push([10, 20]);
        p.push([30]);
        let ps = NestedSlice::from(&p);
        dbg!(&ps);
        assert_eq!(ps.len(), 2);
        assert_eq!(&ps[0], &[10, 20]);
        assert_eq!(&ps[1], &[30]);
    }

    #[test]
    fn test_index_mut() {
        let mut p: NestedArray<u8, N, M> = NestedArray::new();
        let items = [1, 2, 3];
        p.push(items);
        p[0][1] = 99;
        assert_eq!(&p[0], &[1, 99, 3]);
    }
}
