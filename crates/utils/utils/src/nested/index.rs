use crate::{Nested, NestedFixedMut, Offset};

/// Group-level indexing for nested collections, mirroring
/// [`SliceIndex`](std::slice::SliceIndex) with shared and mutable accessors
/// in one trait.
///
/// Implementors:
///
/// - `usize` — the group at that index, as `&[T]` / `&mut [T]`.
/// - `(usize, usize)` — the `(group, element)` pair, as `&T` / `&mut T`.
pub trait NestedIndex<T, O: Offset = usize> {
    type Output: ?Sized;

    /// Returns a shared reference to the output at this location, if in
    /// bounds.
    fn get(self, nested: &(impl Nested<T, O> + ?Sized)) -> Option<&Self::Output>;

    /// Returns a mutable reference to the output at this location, if in
    /// bounds.
    fn get_mut(
        self,
        nested: &mut (impl NestedFixedMut<T, O> + ?Sized),
    ) -> Option<&mut Self::Output>;
}

impl<T, O: Offset> NestedIndex<T, O> for usize {
    type Output = [T];

    #[inline]
    fn get(self, nested: &(impl Nested<T, O> + ?Sized)) -> Option<&Self::Output> {
        if self >= nested.count() {
            return None;
        }
        let starts = nested.starts();
        // starts[self] and starts[self + 1] are valid because self < count.
        nested
            .values()
            .get(starts[self].to_usize()..starts[self + 1].to_usize())
    }

    #[inline]
    fn get_mut(
        self,
        nested: &mut (impl NestedFixedMut<T, O> + ?Sized),
    ) -> Option<&mut Self::Output> {
        if self >= nested.count() {
            return None;
        }
        let starts = nested.starts();
        let (start, end) = (starts[self].to_usize(), starts[self + 1].to_usize());
        nested.values_mut().get_mut(start..end)
    }
}

impl<T, O: Offset> NestedIndex<T, O> for (usize, usize) {
    type Output = T;

    #[inline]
    fn get(self, nested: &(impl Nested<T, O> + ?Sized)) -> Option<&Self::Output> {
        let (group, element) = self;
        NestedIndex::<T, O>::get(group, nested)?.get(element)
    }

    #[inline]
    fn get_mut(
        self,
        nested: &mut (impl NestedFixedMut<T, O> + ?Sized),
    ) -> Option<&mut Self::Output> {
        let (group, element) = self;
        NestedIndex::<T, O>::get_mut(group, nested)?.get_mut(element)
    }
}
