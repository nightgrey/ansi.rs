//! Merge states for the boundary-slice merges.
//!
//! Each state pairs two sorted boundary slices with somewhere to put the
//! result: a bool (predicates), a fresh `SmallVec` (new set), or the left-hand
//! side itself (in-place ops).

use binary_merge::{MergeOperation, MergeState};
use core::cmp::Ordering;
use smallvec::SmallVec;

use super::SmallVecBuilder;

#[inline]
pub(crate) const fn is_odd(x: usize) -> bool {
    (x & 1) != 0
}

#[inline]
pub(crate) const fn is_even(x: usize) -> bool {
    (x & 1) == 0
}

/// The write half of a merge state.
///
/// `ac`/`bc` track whether the respective side is currently "inside" a range,
/// which is just the parity of the boundaries consumed so far.
pub(crate) trait MergeStateMut: MergeState {
    /// Consume one element from each side, keeping a's if `copy`.
    fn advance_both(&mut self, copy: bool) -> bool {
        self.advance_a(1, copy) && self.advance_b(1, false)
    }
    /// Consume `n` elements of a, updating `ac`.
    fn advance_a(&mut self, n: usize, take: bool) -> bool;
    /// Consume `n` elements of b, updating `bc`.
    fn advance_b(&mut self, n: usize, take: bool) -> bool;
    fn ac(&self) -> bool;
    fn bc(&self) -> bool;
}

// ---------------------------------------------------------------------------
// right-hand sides
// ---------------------------------------------------------------------------

/// An iterator that can also show its remaining elements as a slice.
///
/// This is what lets one in-place merge state serve both an owned right-hand
/// side (elements moved out) and a borrowed one (elements cloned).
pub(crate) trait Source<T>: Iterator<Item = T> {
    fn as_slice(&self) -> &[T];

    fn skip_front(&mut self, n: usize) {
        for _ in 0..n {
            let _ = self.next();
        }
    }
}

impl<T, const N: usize> Source<T> for smallvec::IntoIter<T, N> {
    #[inline]
    fn as_slice(&self) -> &[T] {
        smallvec::IntoIter::as_slice(self)
    }
}

/// Borrowed right-hand side: yields clones, drops in O(1).
pub(crate) struct Cloned<'a, T>(pub &'a [T]);

impl<T: Clone> Iterator for Cloned<'_, T> {
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<T> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first.clone())
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.0.len(), Some(self.0.len()))
    }
}

impl<T: Clone> Source<T> for Cloned<'_, T> {
    #[inline]
    fn as_slice(&self) -> &[T] {
        self.0
    }

    #[inline]
    fn skip_front(&mut self, n: usize) {
        self.0 = &self.0[n..];
    }
}

// ---------------------------------------------------------------------------
// in-place
// ---------------------------------------------------------------------------

/// Merges into the left-hand side, reusing its allocation.
pub(crate) struct InPlaceMergeState<'a, T, S, const N: usize> {
    a: SmallVecBuilder<'a, T, N>,
    b: S,
    ac: bool,
    bc: bool,
}

impl<'a, T, S: Source<T>, const N: usize> InPlaceMergeState<'a, T, S, N> {
    pub fn merge<O: MergeOperation<Self>>(a: &'a mut SmallVec<T, N>, b: S, o: O) {
        let mut state = Self {
            a: SmallVecBuilder::new(a),
            b,
            ac: false,
            bc: false,
        };
        o.merge(&mut state);
    }
}

impl<T, S: Source<T>, const N: usize> MergeState for InPlaceMergeState<'_, T, S, N> {
    type A = T;
    type B = T;

    fn a_slice(&self) -> &[T] {
        self.a.source()
    }

    fn b_slice(&self) -> &[T] {
        self.b.as_slice()
    }
}

impl<T, S: Source<T>, const N: usize> MergeStateMut for InPlaceMergeState<'_, T, S, N> {
    #[inline]
    fn advance_a(&mut self, n: usize, take: bool) -> bool {
        self.ac ^= is_odd(n);
        self.a.consume(n, take);
        true
    }

    #[inline]
    fn advance_b(&mut self, n: usize, take: bool) -> bool {
        self.bc ^= is_odd(n);
        if take {
            self.a.extend_from_iter(&mut self.b, n);
        } else {
            self.b.skip_front(n);
        }
        true
    }

    #[inline]
    fn ac(&self) -> bool {
        self.ac
    }

    #[inline]
    fn bc(&self) -> bool {
        self.bc
    }
}

// ---------------------------------------------------------------------------
// predicates
// ---------------------------------------------------------------------------

/// Only records *whether* an element would be produced, and stops at the
/// first one. This is what makes `is_disjoint`/`is_subset` cheap.
pub(crate) struct BoolOpMergeState<'a, T> {
    a: &'a [T],
    b: &'a [T],
    ac: bool,
    bc: bool,
    r: bool,
}

impl<'a, T> BoolOpMergeState<'a, T> {
    pub fn merge<O: MergeOperation<Self>>(a: &'a [T], b: &'a [T], o: O) -> bool {
        let mut state = Self {
            a,
            b,
            ac: false,
            bc: false,
            r: false,
        };
        o.merge(&mut state);
        state.r
    }
}

impl<T> MergeState for BoolOpMergeState<'_, T> {
    type A = T;
    type B = T;

    fn a_slice(&self) -> &[T] {
        self.a
    }

    fn b_slice(&self) -> &[T] {
        self.b
    }
}

impl<T> MergeStateMut for BoolOpMergeState<'_, T> {
    fn advance_a(&mut self, n: usize, take: bool) -> bool {
        self.ac ^= is_odd(n);
        if take {
            self.r = true;
            false
        } else {
            self.a = &self.a[n..];
            true
        }
    }

    fn advance_b(&mut self, n: usize, take: bool) -> bool {
        self.bc ^= is_odd(n);
        if take {
            self.r = true;
            false
        } else {
            self.b = &self.b[n..];
            true
        }
    }

    #[inline]
    fn ac(&self) -> bool {
        self.ac
    }

    #[inline]
    fn bc(&self) -> bool {
        self.bc
    }
}

// ---------------------------------------------------------------------------
// new vector
// ---------------------------------------------------------------------------

/// Builds the result into a fresh `SmallVec`.
pub(crate) struct VecMergeState<'a, T, const N: usize> {
    a: &'a [T],
    b: &'a [T],
    ac: bool,
    bc: bool,
    r: SmallVec<T, N>,
}

impl<'a, T: Clone, const N: usize> VecMergeState<'a, T, N> {
    pub fn merge<O: MergeOperation<Self>>(a: &'a [T], b: &'a [T], o: O) -> SmallVec<T, N> {
        let mut state = Self {
            a,
            b,
            ac: false,
            bc: false,
            r: SmallVec::new(),
        };
        o.merge(&mut state);
        state.r
    }
}

impl<T, const N: usize> MergeState for VecMergeState<'_, T, N> {
    type A = T;
    type B = T;

    fn a_slice(&self) -> &[T] {
        self.a
    }

    fn b_slice(&self) -> &[T] {
        self.b
    }
}

impl<T: Clone, const N: usize> MergeStateMut for VecMergeState<'_, T, N> {
    fn advance_a(&mut self, n: usize, take: bool) -> bool {
        self.ac ^= is_odd(n);
        let (head, tail) = self.a.split_at(n);
        self.a = tail;
        if take {
            self.r.extend_from_slice(head);
        }
        true
    }

    fn advance_b(&mut self, n: usize, take: bool) -> bool {
        self.bc ^= is_odd(n);
        let (head, tail) = self.b.split_at(n);
        self.b = tail;
        if take {
            self.r.extend_from_slice(head);
        }
        true
    }

    #[inline]
    fn ac(&self) -> bool {
        self.ac
    }

    #[inline]
    fn bc(&self) -> bool {
        self.bc
    }
}

// ---------------------------------------------------------------------------
// operations
// ---------------------------------------------------------------------------

pub(crate) struct UnionOp;
pub(crate) struct XorOp;
/// `X` is the multi-cursor-merge threshold: `usize::MAX` disables galloping,
/// which is what you want when the result must be built in order anyway.
pub(crate) struct IntersectionOp<const X: usize>;
pub(crate) struct DiffOp<const X: usize>;

impl<T: Ord, M: MergeStateMut<A = T, B = T>> MergeOperation<M> for UnionOp {
    fn from_a(&self, m: &mut M, n: usize) -> bool {
        m.advance_a(n, !m.bc())
    }
    fn from_b(&self, m: &mut M, n: usize) -> bool {
        m.advance_b(n, !m.ac())
    }
    fn collision(&self, m: &mut M) -> bool {
        m.advance_both(m.ac() == m.bc())
    }
    fn cmp(&self, a: &T, b: &T) -> Ordering {
        a.cmp(b)
    }
}

impl<T: Ord, M: MergeStateMut<A = T, B = T>> MergeOperation<M> for XorOp {
    fn from_a(&self, m: &mut M, n: usize) -> bool {
        m.advance_a(n, true)
    }
    fn from_b(&self, m: &mut M, n: usize) -> bool {
        m.advance_b(n, true)
    }
    fn collision(&self, m: &mut M) -> bool {
        m.advance_both(false)
    }
    fn cmp(&self, a: &T, b: &T) -> Ordering {
        a.cmp(b)
    }
}

impl<T: Ord, M: MergeStateMut<A = T, B = T>, const X: usize> MergeOperation<M>
for IntersectionOp<X>
{
    fn from_a(&self, m: &mut M, n: usize) -> bool {
        m.advance_a(n, m.bc())
    }
    fn from_b(&self, m: &mut M, n: usize) -> bool {
        m.advance_b(n, m.ac())
    }
    fn collision(&self, m: &mut M) -> bool {
        m.advance_both(m.ac() == m.bc())
    }
    fn cmp(&self, a: &T, b: &T) -> Ordering {
        a.cmp(b)
    }
    const MCM_THRESHOLD: usize = X;
}

impl<T: Ord, M: MergeStateMut<A = T, B = T>, const X: usize> MergeOperation<M> for DiffOp<X> {
    fn from_a(&self, m: &mut M, n: usize) -> bool {
        m.advance_a(n, !m.bc())
    }
    fn from_b(&self, m: &mut M, n: usize) -> bool {
        m.advance_b(n, m.ac())
    }
    fn collision(&self, m: &mut M) -> bool {
        m.advance_both(m.ac() != m.bc())
    }
    fn cmp(&self, a: &T, b: &T) -> Ordering {
        a.cmp(b)
    }
    const MCM_THRESHOLD: usize = X;
}