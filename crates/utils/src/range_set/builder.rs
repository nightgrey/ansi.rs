//! In-place result builder over a [`SmallVec`].
//!
//! Replaces the `inplace-vec-builder` dependency, which is tied to the
//! `smallvec::Array` trait removed in smallvec 2. This version needs no
//! `unsafe`: every move is a `swap` or a `rotate` within initialised memory.

use smallvec::SmallVec;

/// Writes a merge result into the left-hand side vector while still reading
/// from it, without allocating unless the result outgrows the input.
///
/// For a backing vector of length `len`:
///
/// ```text
///   [0,  t1)   result written so far
///   [t1, s0)   gap: stale values, dropped on finish
///   [s0, len)  source elements not yet consumed
/// ```
///
/// with `t1 <= s0 <= len`. Finishing rotates the unconsumed tail down onto
/// `t1` and truncates, which drops the gap.
///
/// Note that values dropped via `consume(n, false)` are not dropped at the
/// point of consumption but when the builder finishes. That is invisible for
/// plain data, but matters if `T`'s `Drop` has observable side effects.
pub(crate) struct SmallVecBuilder<'a, T, const N: usize> {
    vec: &'a mut SmallVec<T, N>,
    t1: usize,
    s0: usize,
}

impl<'a, T, const N: usize> SmallVecBuilder<'a, T, N> {
    #[inline]
    pub fn new(vec: &'a mut SmallVec<T, N>) -> Self {
        Self { vec, t1: 0, s0: 0 }
    }

    /// The source elements that have not been consumed yet.
    #[inline]
    pub fn source(&self) -> &[T] {
        &self.vec[self.s0..]
    }

    /// Consume `n` source elements, keeping them in the result if `take`.
    ///
    /// Swapping rather than moving means the displaced stale values end up in
    /// the gap, where the final truncate drops them.
    pub fn consume(&mut self, n: usize, take: bool) {
        debug_assert!(self.s0 + n <= self.vec.len());
        if take {
            // Ascending order is required: at step `i` neither `t1 + i` nor
            // `s0 + i` has been written by an earlier step.
            for i in 0..n {
                self.vec.swap(self.t1 + i, self.s0 + i);
            }
            self.t1 += n;
        }
        self.s0 += n;
    }

    /// Append up to `n` elements from `iter` to the result.
    ///
    /// Fills the gap first; only if the gap runs out does the vector grow,
    /// costing one `reserve` and one rotate of the unconsumed tail.
    pub fn extend_from_iter(&mut self, iter: &mut impl Iterator<Item = T>, n: usize) {
        let gap = self.s0 - self.t1;
        let direct = n.min(gap);

        let mut written = 0;
        while written < direct {
            let Some(value) = iter.next() else { break };
            self.vec[self.t1 + written] = value; // drops the stale value
            written += 1;
        }
        self.t1 += written;
        if written < direct {
            return; // iterator ran short
        }

        let extra = n - direct;
        if extra == 0 {
            return;
        }

        // The gap is now empty (t1 == s0), so make room by appending at the
        // end and rotating the new values into position. `rotate_right`
        // preserves their relative order.
        self.vec.reserve(extra);
        let before = self.vec.len();
        for _ in 0..extra {
            let Some(value) = iter.next() else { break };
            self.vec.push(value);
        }
        let appended = self.vec.len() - before;
        self.vec[self.s0..].rotate_right(appended);
        self.t1 += appended;
        self.s0 += appended;
    }
}

impl<T, const N: usize> Drop for SmallVecBuilder<'_, T, N> {
    fn drop(&mut self) {
        let remaining = self.vec.len() - self.s0;
        if self.t1 < self.s0 {
            self.vec[self.t1..].rotate_left(self.s0 - self.t1);
        }
        self.vec.truncate(self.t1 + remaining);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec(values: &[u16]) -> SmallVec<u16, 4> {
        values.iter().copied().collect()
    }

    #[test]
    fn keep_everything() {
        let mut v = vec(&[1, 2, 3]);
        SmallVecBuilder::new(&mut v).consume(3, true);
        assert_eq!(&v[..], &[1, 2, 3]);
    }

    #[test]
    fn drop_everything() {
        let mut v = vec(&[1, 2, 3]);
        SmallVecBuilder::new(&mut v).consume(3, false);
        assert!(v.is_empty());
    }

    #[test]
    fn keep_alternating() {
        let mut v = vec(&[1, 2, 3, 4, 5, 6]);
        let mut b = SmallVecBuilder::new(&mut v);
        for i in 0..6 {
            b.consume(1, i % 2 == 0);
        }
        drop(b);
        assert_eq!(&v[..], &[1, 3, 5]);
    }

    #[test]
    fn unconsumed_tail_survives() {
        let mut v = vec(&[1, 2, 3, 4, 5]);
        let mut b = SmallVecBuilder::new(&mut v);
        b.consume(1, false);
        b.consume(1, true);
        assert_eq!(b.source(), &[3, 4, 5]);
        drop(b);
        assert_eq!(&v[..], &[2, 3, 4, 5]);
    }

    #[test]
    fn extend_into_gap() {
        let mut v = vec(&[1, 2, 3, 4]);
        let mut b = SmallVecBuilder::new(&mut v);
        b.consume(2, false); // gap of 2
        b.extend_from_iter(&mut [7u16, 8].into_iter(), 2);
        drop(b);
        assert_eq!(&v[..], &[7, 8, 3, 4]);
    }

    #[test]
    fn extend_beyond_gap() {
        let mut v = vec(&[1, 2, 3]);
        let mut b = SmallVecBuilder::new(&mut v);
        b.consume(1, false); // gap of 1
        b.extend_from_iter(&mut [7u16, 8, 9].into_iter(), 3);
        drop(b);
        assert_eq!(&v[..], &[7, 8, 9, 2, 3]);
    }

    #[test]
    fn extend_with_no_gap() {
        let mut v = vec(&[1, 2, 3]);
        let mut b = SmallVecBuilder::new(&mut v);
        b.extend_from_iter(&mut [7u16].into_iter(), 1);
        drop(b);
        assert_eq!(&v[..], &[7, 1, 2, 3]);
    }

    #[test]
    fn interleaved() {
        let mut v = vec(&[1, 2, 3, 4]);
        let mut b = SmallVecBuilder::new(&mut v);
        b.consume(1, true); // [1] | | [2,3,4]
        b.extend_from_iter(&mut [9u16].into_iter(), 1); // [1,9] | | [2,3,4]
        b.consume(1, false); // [1,9] |2| [3,4]
        b.consume(1, true); // [1,9,3] | | [4]
        drop(b);
        assert_eq!(&v[..], &[1, 9, 3, 4]);
    }

    #[test]
    fn empty_input() {
        let mut v: SmallVec<u16, 4> = SmallVec::new();
        let mut b = SmallVecBuilder::new(&mut v);
        b.extend_from_iter(&mut [1u16, 2].into_iter(), 2);
        drop(b);
        assert_eq!(&v[..], &[1, 2]);
    }

    #[test]
    fn short_iterator_is_not_a_panic() {
        let mut v = vec(&[1, 2, 3]);
        let mut b = SmallVecBuilder::new(&mut v);
        b.consume(2, false);
        b.extend_from_iter(&mut [9u16].into_iter(), 3);
        drop(b);
        assert_eq!(&v[..], &[9, 3]);
    }
}