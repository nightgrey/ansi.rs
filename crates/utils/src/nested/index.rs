use crate::{Nested, NestedConstructor, NestedMut, NestedSlice};

pub trait NestedIndex<'a, T> {
    type Output;

    /// Returns a shared reference to the output at this location, if in
    /// bounds.
    fn get(self, nested: &'a (impl Nested<T> + ?Sized)) -> Option<Self::Output>;

    /// Returns a pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    unsafe fn get_unchecked(self, nested: &'a (impl Nested<T> + ?Sized)) -> Self::Output;

    /// Returns a shared reference to the output at this location, panicking
    /// if out of bounds.
    #[track_caller]
    fn index(self, nested: &'a (impl Nested<T> + ?Sized)) -> Self::Output;

    /// Returns the length of the output at this location, if in bounds.
    fn get_len(self, nested: &'a (impl Nested<T> + ?Sized)) -> Option<usize>;
}

pub trait NestedIndexMut<'a, T> {
    type Output;
    

    /// Returns a mutable reference to the output at this location, if in bounds.
    fn get_mut(self, nested: &'a mut (impl NestedMut<T> + ?Sized)) -> Option<Self::Output>;

    /// Returns a mutable pointer to the output at this location, without
    /// performing any bounds checking.
    ///
    /// Calling this method with an out-of-bounds index or a dangling `slice` pointer
    /// is *[undefined behavior]* even if the resulting pointer is not used.
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    unsafe fn get_unchecked_mut(
        self,
        nested: &'a mut (impl NestedMut<T> + ?Sized),
    ) -> Self::Output;

    /// Returns a mutable reference to the output at this location, panicking
    /// if out of bounds.
    #[track_caller]
    fn index_mut(self, nested: &'a mut (impl NestedMut<T> + ?Sized)) -> Self::Output;
}

impl<'a, T> NestedIndex<'a, T> for usize where T: 'a {
    type Output = &'a [T];

    fn get(self, nested: &'a (impl Nested<T> + ?Sized)) -> Option<Self::Output> {
        if self >= nested.len() {
            return None;
        }
        Some(unsafe { NestedIndex::get_unchecked(self, nested) })
    }

    unsafe fn get_unchecked(self, nested: &'a (impl Nested<T> + ?Sized)) -> Self::Output {
        unsafe {
            let starts = nested.as_indexes();
            let start = starts.get_unchecked(self);
            let end = starts.get_unchecked(self + 1);
            nested.as_inner().get_unchecked(*start..*end)
        }
    }

    #[track_caller]
    fn index(self, nested: &'a (impl Nested<T> + ?Sized)) -> Self::Output {
        if self < nested.len() {
            let starts = nested.as_indexes();
            unsafe {
                let start = starts.get_unchecked(self);
                let end = starts.get_unchecked(self + 1);
                &nested.as_inner()[*start..*end]
            }
        } else {
            nested_index_fail(self, self + 1, nested.len())
        }
    }

    fn get_len(self, nested: &(impl Nested<T> + ?Sized)) -> Option<usize> {
        if self < nested.len() {
            let starts = nested.as_indexes();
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
        let starts = nested.as_indexes().get_unchecked(start..=end);
        let values = nested
            .as_inner()
            .get_unchecked(..starts.last().copied().unwrap());
        NestedSlice::from_raw_parts(values, starts)
    }
}

impl<'a, T> NestedIndexMut<'a, T> for usize where T: 'a {
    type Output = &'a mut [T];

    fn get_mut(self, nested: &'a mut (impl NestedMut<T> + ?Sized)) -> Option<Self::Output> {
        if self >= nested.len() {
            return None;
        }
        let starts = nested.as_indexes_mut();
        // indices[self] and indices[self+1] are guaranteed valid because self < len
        let range = starts[self]..starts[self + 1];
        nested.as_inner_mut().get_mut(range)
    }

    unsafe fn get_unchecked_mut(
        self,
        nested: &'a mut (impl NestedMut<T> + ?Sized),
    ) -> Self::Output {
        let starts = nested.as_indexes_mut();
        let range = starts[self]..starts[self + 1];
        unsafe { nested.as_inner_mut().get_unchecked_mut(range) }
    }

    #[track_caller]
    fn index_mut(self, nested: &'a mut (impl NestedMut<T> + ?Sized)) -> Self::Output {
        if self < nested.len() {
            let starts = nested.as_indexes_mut();
            let range = starts[self]..starts[self + 1];
            &mut nested.as_inner_mut()[range]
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
