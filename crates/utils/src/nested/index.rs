use crate::{Nested, NestedMut, NestedSlice};
use std::ops;
use std::slice::SliceIndex;

pub trait NestedIndex<T> {
    type Output<'a>
    where
        T: 'a;

    /// Returns a shared reference to the output at this location, if in
    /// bounds.
    fn get(self, nested: &(impl Nested<T> + ?Sized)) -> Option<Self::Output<'_>>;

    /// Returns a pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    unsafe fn get_unchecked(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_>;

    /// Returns a shared reference to the output at this location, panicking
    /// if out of bounds.
    #[track_caller]
    fn index(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_>;

    /// Returns the length of the output at this location, if in bounds.
    fn get_len(self, nested: &(impl Nested<T> + ?Sized)) -> Option<usize>;
}

pub trait NestedIndexMut<T> {
    type Output<'a>
    where
        T: 'a;

    /// Returns a mutable reference to the output at this location, if in bounds.
    fn get_mut(self, nested: &mut (impl NestedMut<T> + ?Sized)) -> Option<Self::Output<'_>>;

    /// Returns a mutable pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    unsafe fn get_unchecked_mut(
        self,
        nested: &mut (impl NestedMut<T> + ?Sized),
    ) -> Self::Output<'_>;

    /// Returns a mutable reference to the output at this location, panicking
    /// if out of bounds.
    #[track_caller]
    fn index_mut(self, nested: &mut (impl NestedMut<T> + ?Sized)) -> Self::Output<'_>;
}

impl<T> NestedIndex<T> for usize {
    type Output<'a>
        = &'a [T]
    where
        T: 'a;

    fn get(self, nested: &(impl Nested<T> + ?Sized)) -> Option<Self::Output<'_>> {
        if self >= nested.len() {
            return None;
        }
        Some(unsafe { NestedIndex::get_unchecked(self, nested) })
    }

    unsafe fn get_unchecked(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        unsafe {
            let starts = nested.starts();
            let start = starts.get_unchecked(self);
            let end = starts.get_unchecked(self + 1);
            nested.values().get_unchecked(*start..*end)
        }
    }

    #[track_caller]
    fn index(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        if self < nested.len() {
            let starts = nested.starts();
            unsafe {
                let start = starts.get_unchecked(self);
                let end = starts.get_unchecked(self + 1);
                &nested.values()[*start..*end]
            }
        } else {
            nested_index_fail(self, self + 1, nested.len())
        }
    }

    fn get_len(self, nested: &(impl Nested<T> + ?Sized)) -> Option<usize> {
        if self < nested.len() {
            let starts = nested.starts();
            unsafe {
                let start = *starts.get_unchecked(self);
                let end = *starts.get_unchecked(self + 1);
                Some(end - start)
            }
        } else {
            None
        }
    }
}

/// Builds the view over the groups delimited by `starts[start..=end]`
/// (i.e. groups `start..end`).
///
/// The view keeps the original (absolute) start indices, so its buffer is the
/// original one truncated to the end of its last group; `values()`/`as_slice()`
/// on the view may therefore include elements that precede its first group.
/// Group access (`get`, `iter`, indexing) is exact.
///
/// # Safety
///
/// Requires `start <= end` and `end < nested.starts().len()`.
unsafe fn subview<T>(
    nested: &(impl Nested<T> + ?Sized),
    start: usize,
    end: usize,
) -> NestedSlice<'_, T> {
    unsafe {
        let starts = nested.starts().get_unchecked(start..=end);
        let values = nested
            .values()
            .get_unchecked(..starts.last().copied().unwrap());
        NestedSlice::from_raw(values, starts)
    }
}
impl<T> NestedIndex<T> for ops::Range<usize> {
    type Output<'a>
        = NestedSlice<'a, T>
    where
        T: 'a;

    fn get(self, nested: &(impl Nested<T> + ?Sized)) -> Option<Self::Output<'_>> {
        if self.start > self.end || self.end > nested.len() {
            return None;
        }
        if nested.starts().is_empty() {
            // Only reachable for `0..0` on an empty nested structure.
            return Some(NestedSlice::default());
        }
        // SAFETY: `start <= end <= len`, and `starts` has `len + 1` entries.
        Some(unsafe { subview(nested, self.start, self.end) })
    }

    unsafe fn get_unchecked(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        unsafe { subview(nested, self.start, self.end) }
    }

    fn index(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        match self.clone().get(nested) {
            Some(slice) => slice,
            None => nested_index_fail(self.start, self.end, nested.len()),
        }
    }

    fn get_len(self, nested: &(impl Nested<T> + ?Sized)) -> Option<usize> {
        if self.start > self.end || self.end > nested.len() {
            return None;
        }
        let starts = nested.starts();
        if starts.is_empty() {
            return Some(0);
        }
        // SAFETY: `start <= end <= len < starts.len()`.
        unsafe { Some(*starts.get_unchecked(self.end) - *starts.get_unchecked(self.start)) }
    }
}
impl<T> NestedIndex<T> for ops::RangeInclusive<usize> {
    type Output<'a>
        = NestedSlice<'a, T>
    where
        T: 'a;

    fn get(self, nested: &(impl Nested<T> + ?Sized)) -> Option<Self::Output<'_>> {
        if self.start() > self.end() || *self.end() >= nested.len() {
            return None;
        }
        // SAFETY: `start <= end + 1 <= len`, and `starts` has `len + 1` entries.
        Some(unsafe { subview(nested, *self.start(), *self.end() + 1) })
    }

    unsafe fn get_unchecked(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        unsafe { subview(nested, *self.start(), *self.end() + 1) }
    }

    fn index(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        match self.clone().get(nested) {
            Some(slice) => slice,
            None => {
                nested_index_fail(*self.start(), self.end().saturating_add(1), nested.len())
            }
        }
    }

    fn get_len(self, nested: &(impl Nested<T> + ?Sized)) -> Option<usize> {
        if self.start() > self.end() || *self.end() >= nested.len() {
            return None;
        }
        let starts = nested.starts();
        // SAFETY: `start <= end + 1 <= len < starts.len()`.
        unsafe {
            Some(*starts.get_unchecked(*self.end() + 1) - *starts.get_unchecked(*self.start()))
        }
    }
}

/// Indexing by `(group, element)`: yields a single `&T` — the `element`-th
/// value of the `group`-th group.
///
/// ```
/// use utils::{Nested, NestedVec, nested};
/// let nv: NestedVec<u8, 8, 8> = nested![[1, 2], [3]];
/// assert_eq!(nv.get((0, 1)), Some(&2));
/// assert_eq!(nv.get((1, 1)), None);
/// ```
impl<T> NestedIndex<T> for (usize, usize) {
    type Output<'a>
        = &'a T
    where
        T: 'a;

    fn get(self, nested: &(impl Nested<T> + ?Sized)) -> Option<Self::Output<'_>> {
        let (group, element) = self;
        NestedIndex::get(group, nested)?.get(element)
    }

    unsafe fn get_unchecked(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        let (group, element) = self;
        unsafe { NestedIndex::get_unchecked(group, nested).get_unchecked(element) }
    }

    #[track_caller]
    fn index(self, nested: &(impl Nested<T> + ?Sized)) -> Self::Output<'_> {
        let (group, element) = self;
        &NestedIndex::index(group, nested)[element]
    }

    /// A single element has length 1 whenever the location is in bounds.
    fn get_len(self, nested: &(impl Nested<T> + ?Sized)) -> Option<usize> {
        self.get(nested).map(|_| 1)
    }
}

/// Mutable indexing by `(group, element)`: yields `&mut T`.
impl<T> NestedIndexMut<T> for (usize, usize) {
    type Output<'a>
        = &'a mut T
    where
        T: 'a;

    fn get_mut(self, nested: &mut (impl NestedMut<T> + ?Sized)) -> Option<Self::Output<'_>> {
        let (group, element) = self;
        NestedIndexMut::get_mut(group, nested)?.get_mut(element)
    }

    unsafe fn get_unchecked_mut(
        self,
        nested: &mut (impl NestedMut<T> + ?Sized),
    ) -> Self::Output<'_> {
        let (group, element) = self;
        unsafe { NestedIndexMut::get_unchecked_mut(group, nested).get_unchecked_mut(element) }
    }

    #[track_caller]
    fn index_mut(self, nested: &mut (impl NestedMut<T> + ?Sized)) -> Self::Output<'_> {
        let (group, element) = self;
        &mut NestedIndexMut::index_mut(group, nested)[element]
    }
}

impl<T> NestedIndexMut<T> for usize {
    type Output<'a>
        = &'a mut [T]
    where
        T: 'a;

    fn get_mut(self, nested: &mut (impl NestedMut<T> + ?Sized)) -> Option<Self::Output<'_>> {
        if self >= nested.len() {
            return None;
        }
        let starts = nested.starts_mut();
        // indices[self] and indices[self+1] are guaranteed valid because self < len
        let range = starts[self]..starts[self + 1];
        nested.values_mut().get_mut(range)
    }

    unsafe fn get_unchecked_mut(
        self,
        nested: &mut (impl NestedMut<T> + ?Sized),
    ) -> Self::Output<'_> {
        let starts = nested.starts_mut();
        let range = starts[self]..starts[self + 1];
        unsafe { nested.values_mut().get_unchecked_mut(range) }
    }

    #[track_caller]
    fn index_mut(self, nested: &mut (impl NestedMut<T> + ?Sized)) -> Self::Output<'_> {
        if self < nested.len() {
            let starts = nested.starts_mut();
            let range = starts[self]..starts[self + 1];
            &mut nested.values_mut()[range]
        } else {
            nested_index_fail(self, self + 1, nested.len())
        }
    }
}

// TODO: ops::Range
#[cfg_attr(not(panic = "immediate-abort"), inline(never), cold)]
#[cfg_attr(panic = "immediate-abort", inline)]
#[track_caller]
fn nested_index_fail(start: usize, end: usize, len: usize) -> ! {
    if start > len {
        panic!("range start index {start} out of range for nested slice of length {len}",)
    }

    if end > len {
        panic!("range end index {end} out of range for nested slice of length {len}",)
    }

    if start > end {
        panic!("nested index starts at {start} but ends at {end}",)
    }

    // Only reachable if the range was a `RangeInclusive` or a
    // `RangeToInclusive`, with `end == len`.
    panic!("range end index {end} out of range for nested slice of length {len}",)
}
