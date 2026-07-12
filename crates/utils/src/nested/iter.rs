use crate::NestedSlice;

/// Iterator over the groups of a nested collection.
#[derive(Debug, Clone)]
pub struct NestedIter<'a, T> {
    starts: &'a [usize],
    inner: &'a [T],
    i: usize,
    len: usize,
}

impl<'a, T> NestedIter<'a, T> {
    pub const fn from_parts(starts: &'a [usize], inner: &'a [T], start: usize, end: usize) -> Self {
        Self {
            starts,
            inner,
            i: start,
            len: end,
        }
    }
    #[must_use]
    pub const fn new(nested: NestedSlice<'a, T>) -> Self {
        Self::from_parts(
            nested.starts,
            nested.values,
            0,
            nested.starts.len().saturating_sub(1),
        )
    }
}

impl<'a, T> Iterator for NestedIter<'a, T> {
    type Item = &'a [T];

    fn next(&mut self) -> Option<Self::Item> {
        let i = self.i;

        if i >= self.len {
            return None;
        }
        let start = self.starts[i];
        let end = self.starts[i + 1];
        let item = unsafe { self.inner.get_unchecked(start..end) };
        self.i += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.len.saturating_sub(self.i);
        (remaining, Some(remaining))
    }
}

impl<T> ExactSizeIterator for NestedIter<'_, T> {}

impl<T> core::iter::FusedIterator for NestedIter<'_, T> {}

/// Iterator over the groups of a nested collection, yielding mutable slices.
#[derive(Debug)]
pub struct NestedIterMut<'a, T> {
    starts: &'a [usize],
    /// The not-yet-yielded tail of the buffer.
    values: &'a mut [T],
    /// Absolute index (into the original buffer) of `values[0]`.
    consumed: usize,
    i: usize,
    len: usize,
}

impl<'a, T> NestedIterMut<'a, T> {
    pub fn from_parts(starts: &'a [usize], values: &'a mut [T]) -> Self {
        Self {
            len: starts.len().saturating_sub(1),
            starts,
            values,
            consumed: 0,
            i: 0,
        }
    }
}

impl<'a, T> Iterator for NestedIterMut<'a, T> {
    type Item = &'a mut [T];

    fn next(&mut self) -> Option<Self::Item> {
        if self.i >= self.len {
            return None;
        }
        let start = self.starts[self.i];
        let end = self.starts[self.i + 1];
        self.i += 1;

        // Detach the tail so the yielded group borrows the buffer for 'a
        // rather than for this call's borrow of `self`.
        let values = std::mem::take(&mut self.values);
        // `start >= consumed` by monotonicity; the skipped gap is nonzero only
        // for views whose starts are offset into a larger buffer.
        let values = values.split_at_mut(start - self.consumed).1;
        let (group, rest) = values.split_at_mut(end - start);
        self.values = rest;
        self.consumed = end;
        Some(group)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.len.saturating_sub(self.i);
        (remaining, Some(remaining))
    }
}

impl<T> ExactSizeIterator for NestedIterMut<'_, T> {}

impl<T> core::iter::FusedIterator for NestedIterMut<'_, T> {}
