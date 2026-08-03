//! [`BitIndex`]: the one trait that lets every bitmap method take either a
//! single bit or any kind of range.
//!
//! This is what collapses the old `set`/`set_range`, `unset`/`unset_range`,
//! `is_range_set`/`is_range_unset` pairs into one method each.
//!
//! # Why it resolves rather than operating
//!
//! The obvious shape — `trait BitIndex<T>` implemented *for each bitmap* —
//! needs one impl per (bitmap, index) pair: four containers times seven index
//! shapes is twenty-eight impls, each holding real logic that can drift.
//!
//! Instead the index type's only job is to turn itself into a `Range<usize>`
//! given the bitmap's length. That is seven one-line impls total, none of which
//! know a bitmap exists, and the operations stay inherent methods generated
//! once in [`bitmap_macros`](super::r#impl).
//!
//! # Resolution
//!
//! | index | resolves to | grows a growable bitmap? |
//! |---|---|---|
//! | `n` | `n..n + 1` | yes |
//! | `a..b` | `a..b` | yes |
//! | `a..=b` | `a..b + 1` | yes |
//! | `a..` | `a..len` | no |
//! | `..b` | `0..b` | yes |
//! | `..=b` | `0..b + 1` | yes |
//! | `..` | `0..len` | no |
//!
//! Only the open-ended forms depend on `len`, and those are bounded by it by
//! construction — which is why growth stays well defined: a range that can
//! extend past the end never needed the length to resolve in the first place.
//!
//! # Examples
//!
//! ```rust
//! use utils::ranged_bitmap::BitmapVec;
//!
//! let mut bitmap = BitmapVec::new();
//!
//! bitmap.set(5);        // one bit
//! bitmap.set(10..20);   // a range
//! bitmap.set(..3);      // from the start
//! bitmap.unset(..);     // everything that exists
//!
//! assert_eq!(bitmap.count_ones(), 0);
//! assert_eq!(bitmap.len(), 20);
//! ```

use core::ops::{Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};

/// A bit index or range of bit indices, resolvable against a bitmap length.
///
/// See the [module docs](self) for the resolution table. Implemented for
/// `usize` and all six `Range*` types; you should not need to implement it
/// yourself.
pub trait BitIndex {
    /// Resolve to concrete bit bounds against a bitmap of `len` bits.
    ///
    /// The returned range is always well formed (`start <= end`). A backwards
    /// range is a caller bug: it trips a debug assertion, and resolves to an
    /// empty range in release builds rather than underflowing downstream.
    fn resolve(self, len: usize) -> Range<usize>;
}

/// Normalize a resolved range, catching backwards bounds in debug builds.
#[inline(always)]
const fn normalize(start: usize, end: usize) -> Range<usize> {
    debug_assert!(start <= end, "bit range starts after it ends");

    if start > end {
        start..start
    } else {
        start..end
    }
}

impl BitIndex for usize {
    #[inline]
    fn resolve(self, _len: usize) -> Range<usize> {
        self..self + 1
    }
}

impl BitIndex for Range<usize> {
    #[inline]
    fn resolve(self, _len: usize) -> Range<usize> {
        normalize(self.start, self.end)
    }
}

impl BitIndex for RangeInclusive<usize> {
    #[inline]
    fn resolve(self, _len: usize) -> Range<usize> {
        let (start, end) = self.into_inner();

        // `..=usize::MAX` cannot be represented as a half-open range; saturate
        // rather than wrap. No real bitmap reaches that bit anyway.
        normalize(start, end.saturating_add(1))
    }
}

impl BitIndex for RangeFrom<usize> {
    #[inline]
    fn resolve(self, len: usize) -> Range<usize> {
        // Starting past the end is an empty range, not a backwards one.
        self.start..len.max(self.start)
    }
}

impl BitIndex for RangeTo<usize> {
    #[inline]
    fn resolve(self, _len: usize) -> Range<usize> {
        0..self.end
    }
}

impl BitIndex for RangeToInclusive<usize> {
    #[inline]
    fn resolve(self, _len: usize) -> Range<usize> {
        0..self.end.saturating_add(1)
    }
}

impl BitIndex for RangeFull {
    #[inline]
    fn resolve(self, len: usize) -> Range<usize> {
        0..len
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The resolution table in the module docs, asserted.
    #[test]
    fn resolution_table() {
        const LEN: usize = 10;

        assert_eq!(5.resolve(LEN), 5..6);
        assert_eq!((3..7).resolve(LEN), 3..7);
        assert_eq!((3..=7).resolve(LEN), 3..8);
        assert_eq!((3..).resolve(LEN), 3..10);
        assert_eq!((..7).resolve(LEN), 0..7);
        assert_eq!((..=7).resolve(LEN), 0..8);
        assert_eq!((..).resolve(LEN), 0..10);
    }

    /// Only the open-ended forms consult the length.
    #[test]
    fn only_open_ended_forms_use_len() {
        for len in [0, 1, 10, 1000] {
            assert_eq!(5.resolve(len), 5..6);
            assert_eq!((3..7).resolve(len), 3..7);
            assert_eq!((..7).resolve(len), 0..7);

            assert_eq!((3..).resolve(len), 3..len.max(3));
            assert_eq!((..).resolve(len), 0..len);
        }
    }

    /// A `RangeFrom` past the end is empty, never backwards.
    #[test]
    fn range_from_past_the_end_is_empty() {
        let resolved = (50..).resolve(10);

        assert!(resolved.is_empty());
        assert_eq!(resolved, 50..50);
    }

    /// An empty bitmap resolves the open-ended forms to nothing.
    #[test]
    fn empty_bitmap_resolves_to_empty() {
        assert!((..).resolve(0).is_empty());
        assert!((0..).resolve(0).is_empty());
    }

    /// The inclusive forms saturate instead of overflowing.
    #[test]
    fn inclusive_forms_saturate() {
        assert_eq!((0..=usize::MAX).resolve(0), 0..usize::MAX);
        assert_eq!((..=usize::MAX).resolve(0), 0..usize::MAX);
    }

    /// A backwards range resolves to empty rather than underflowing.
    #[test]
    #[cfg(not(debug_assertions))]
    fn backwards_range_is_empty_in_release() {
        assert!((20..10).resolve(100).is_empty());
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "starts after it ends")]
    fn backwards_range_panics_in_debug() {
        #[allow(clippy::reversed_empty_ranges)]
        let _ = (20..10).resolve(100);
    }
}
