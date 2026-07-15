use crate::{NestedSlice, Offset};

/// Iterator over the groups of a nested collection.
#[derive(Debug, Clone)]
pub struct NestedIter<'a, T, O: Offset = usize> {
    starts: &'a [O],
    inner: &'a [T],
    i: usize,
    len: usize,
}

impl<'a, T, O: Offset> NestedIter<'a, T, O> {
    pub const fn from_parts(starts: &'a [O], inner: &'a [T], start: usize, end: usize) -> Self {
        Self {
            starts,
            inner,
            i: start,
            len: end,
        }
    }
    #[must_use]
    pub const fn new(nested: NestedSlice<'a, T, O>) -> Self {
        Self::from_parts(
            nested.starts,
            nested.values,
            0,
            nested.starts.len().saturating_sub(1),
        )
    }
}

impl<'a, T, O: Offset> Iterator for NestedIter<'a, T, O> {
    type Item = &'a [T];

    fn next(&mut self) -> Option<Self::Item> {
        let i = self.i;

        if i >= self.len {
            return None;
        }
        let start = self.starts[i].to_usize();
        let end = self.starts[i + 1].to_usize();
        let item = unsafe { self.inner.get_unchecked(start..end) };
        self.i += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.len.saturating_sub(self.i);
        (remaining, Some(remaining))
    }
}

impl<T, O: Offset> ExactSizeIterator for NestedIter<'_, T, O> {}

impl<T, O: Offset> core::iter::FusedIterator for NestedIter<'_, T, O> {}

/// Iterator over the groups of a nested collection, yielding mutable slices.
#[derive(Debug)]
pub struct NestedIterMut<'a, T, O: Offset = usize> {
    starts: &'a [O],
    /// The not-yet-yielded tail of the buffer.
    values: &'a mut [T],
    /// Absolute index (into the original buffer) of `values[0]`.
    consumed: usize,
    i: usize,
    len: usize,
}

impl<'a, T, O: Offset> NestedIterMut<'a, T, O> {
    pub fn from_parts(starts: &'a [O], values: &'a mut [T]) -> Self {
        Self {
            len: starts.len().saturating_sub(1),
            starts,
            values,
            consumed: 0,
            i: 0,
        }
    }
}

impl<'a, T, O: Offset> Iterator for NestedIterMut<'a, T, O> {
    type Item = &'a mut [T];

    fn next(&mut self) -> Option<Self::Item> {
        if self.i >= self.len {
            return None;
        }
        let start = self.starts[self.i].to_usize();
        let end = self.starts[self.i + 1].to_usize();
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

impl<T, O: Offset> ExactSizeIterator for NestedIterMut<'_, T, O> {}

impl<T, O: Offset> core::iter::FusedIterator for NestedIterMut<'_, T, O> {}
