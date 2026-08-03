//! One test suite, run against every bitmap flavour.
//!
//! The containers differ only in storage, so the behavioural tests are written
//! once as macros and instantiated per type — the same reason the
//! implementations themselves live in [`bitmap_macros`](super::r#impl). Anything that
//! is genuinely per-flavour (growth for the growable types, panics for the
//! fixed ones) lives in its own macro.
//!
//! The `oracle!` tests are the safety net: they drive a container and a naive
//! `Vec<bool>` model through the same random operations and compare every
//! observable after each one.

use super::bits::Bits;
use super::{BitmapArray, BitmapVec, SmallBitmapVec};

/// The ranges every suite probes: single bits, exact blocks, block-straddling
/// spans, and spans several blocks wide.
const RANGES: [(usize, usize); 9] = [
    (0, 1),     // single bit at the start
    (10, 5),    // small range in the middle
    (0, 64),    // exactly one block
    (0, 65),    // spans two blocks
    (100, 100), // arbitrary range
    (200, 56),  // range at the end
    (0, 256),   // several whole blocks
    (128, 128), // second half
    (50, 150),  // large range spanning multiple blocks
];

/// Behaviour shared by every bitmap, growable or fixed.
///
/// `$new` must produce a bitmap of at least 512 bits (fixed flavours) or an
/// empty one that will grow that far (growable flavours).
macro_rules! shared_suite {
    ($name:ident, $new:expr) => {
        mod $name {
            use super::*;

            /// Set bits one at a time and read them back individually.
            #[test]
            fn get_matches_set() {
                let mut bitmap = $new;

                for bit in [0, 1, 63, 64, 65, 127, 128, 255, 256] {
                    bitmap.set(bit);
                }

                for bit in 0..300 {
                    let expected = matches!(bit, 0 | 1 | 63 | 64 | 65 | 127 | 128 | 255 | 256);

                    assert_eq!(bitmap.get(bit), expected, "bit {bit}");
                }
            }

            /// `set_range` must agree with setting each bit individually.
            #[test]
            fn set_range_matches_individual() {
                for (start, len) in RANGES {
                    let mut ranged = $new;
                    let mut individual = $new;

                    ranged.set(start..start + len);

                    for i in 0..len {
                        individual.set(start + i);
                    }

                    for bit in 0..(start + len + 10) {
                        assert_eq!(
                            ranged.get(bit),
                            individual.get(bit),
                            "bit {bit} for range ({start}, {len})"
                        );
                    }
                }
            }

            /// `unset_range` must agree with unsetting each bit individually.
            #[test]
            fn unset_range_matches_individual() {
                for (start, len) in RANGES {
                    let mut ranged = $new;
                    let mut individual = $new;

                    ranged.set(..start + len + 10);
                    individual.set(..start + len + 10);

                    ranged.unset(start..start + len);

                    for i in 0..len {
                        individual.unset(start + i);
                    }

                    for bit in 0..(start + len + 10) {
                        assert_eq!(
                            ranged.get(bit),
                            individual.get(bit),
                            "bit {bit} for range ({start}, {len})"
                        );
                    }
                }
            }

            /// Ranges that straddle block boundaries are the classic off-by-one trap.
            #[test]
            fn block_boundaries() {
                let boundaries = [
                    (0, 1),   // first bit
                    (63, 1),  // end of first block
                    (64, 1),  // start of second block
                    (62, 4),  // spans a block boundary
                    (127, 1), // end of second block
                    (128, 1), // start of third block
                    (126, 4), // spans another boundary
                    (0, 64),  // exactly one block
                    (0, 65),  // one block plus one
                    (64, 64), // exactly the second block
                ];

                for (start, len) in boundaries {
                    let mut bitmap = $new;

                    bitmap.set(start..start + len);

                    for bit in start..start + len {
                        assert!(bitmap.get(bit), "bit {bit} should be set ({start}, {len})");
                    }
                    assert!(bitmap.is_set(start..start + len), "({start}, {len})");
                    assert_eq!(bitmap.count_ones(), len, "({start}, {len})");

                    bitmap.unset(start..start + len);

                    for bit in start..start + len {
                        assert!(!bitmap.get(bit), "bit {bit} should be clear ({start}, {len})");
                    }
                    assert!(bitmap.is_unset(start..start + len), "({start}, {len})");
                    assert_eq!(bitmap.count_ones(), 0, "({start}, {len})");
                }
            }

            /// `count_zeros` counts within `len`, never the padding up to `capacity`.
            #[test]
            fn counts_are_bounded_by_len() {
                let mut bitmap = $new;

                bitmap.set(10..10 + 20);

                assert_eq!(bitmap.count_ones(), 20);
                assert_eq!(bitmap.count_zeros(), bitmap.len() - 20);
                assert_eq!(bitmap.count_ones() + bitmap.count_zeros(), bitmap.len());

                bitmap.unset(15..15 + 10);

                assert_eq!(bitmap.count_ones(), 10);
                assert_eq!(bitmap.count_zeros(), bitmap.len() - 10);
            }

            /// `capacity` is always derived from `blocks`, and `len` never exceeds it.
            #[test]
            fn sizing_relationships_hold() {
                let mut bitmap = $new;

                assert_eq!(bitmap.capacity(), bitmap.count() * usize::BITS as usize);
                assert!(bitmap.len() <= bitmap.capacity());

                bitmap.set(200);

                assert_eq!(bitmap.capacity(), bitmap.count() * usize::BITS as usize);
                assert!(bitmap.len() <= bitmap.capacity());
                assert!(bitmap.len() > 200);
            }

            /// Zero-length operations are no-ops, never panics.
            #[test]
            fn empty_ranges_are_noops() {
                let mut bitmap = $new;

                bitmap.set(100..100 + 0);
                bitmap.unset(100..100 + 0);

                assert!(bitmap.is_set(100..100 + 0));
                assert!(bitmap.is_unset(100..100 + 0));
                assert_eq!(bitmap.count_ones(), 0);
                assert_eq!(bitmap.iter_range(100..100 + 0).count(), 0);
            }

            /// `iter` walks exactly `len` bits and agrees with `get`.
            #[test]
            fn iter_matches_get() {
                let mut bitmap = $new;

                bitmap.set(5);
                bitmap.set(7);
                bitmap.set(70);

                let collected: Vec<bool> = bitmap.iter().collect();

                assert_eq!(collected.len(), bitmap.len());

                for (bit, value) in collected.iter().enumerate() {
                    assert_eq!(*value, bitmap.get(bit), "bit {bit}");
                }
            }

            /// `iter` is exact-sized, so `size_hint` must stay tight throughout.
            #[test]
            fn iter_size_hint_is_exact() {
                let mut bitmap = $new;

                bitmap.set(100);

                let mut iter = bitmap.iter();
                let mut remaining = bitmap.len();

                assert_eq!(iter.size_hint(), (remaining, Some(remaining)));

                while iter.next().is_some() {
                    remaining -= 1;

                    assert_eq!(iter.size_hint(), (remaining, Some(remaining)));
                }

                assert_eq!(remaining, 0);
            }

            /// Iterating backwards yields the same bits in reverse.
            #[test]
            fn iter_is_double_ended() {
                let mut bitmap = $new;

                bitmap.set(3);
                bitmap.set(64);

                let forward: Vec<bool> = bitmap.iter().collect();
                let mut backward: Vec<bool> = bitmap.iter().rev().collect();

                backward.reverse();

                assert_eq!(forward, backward);
            }

            /// `iter_range` yields exactly `len` bits, even past the end.
            #[test]
            fn iter_range_matches_get() {
                for (start, len) in RANGES {
                    let mut bitmap = $new;

                    for i in (0..len).step_by(3) {
                        bitmap.set(start + i);
                    }

                    let collected: Vec<bool> = bitmap.iter_range(start..start + len).collect();
                    let expected: Vec<bool> = (0..len).map(|i| bitmap.get(start + i)).collect();

                    assert_eq!(collected.len(), len, "({start}, {len})");
                    assert_eq!(collected, expected, "({start}, {len})");
                }
            }

            /// Reading past the end is well defined: clear, never a panic.
            #[test]
            fn past_the_end_reads_clear() {
                let bitmap = $new;
                let past = bitmap.len() + 1000;

                assert!(!bitmap.get(past));
                assert!(!bitmap.is_set(past..past + 10));
                assert!(bitmap.is_unset(past..past + 10));
                assert_eq!(bitmap.first_set(past..), None);
                assert_eq!(bitmap.iter_range(past..past + 4).collect::<Vec<_>>(), vec![false; 4]);
            }

            /// `ranges` reports the maximal runs of set bits.
            #[test]
            fn ranges_reports_runs() {
                let mut bitmap = $new;

                bitmap.set(3..3 + 4);
                bitmap.set(70..70 + 2);
                bitmap.set(200);

                assert_eq!(
                    bitmap.ranges().collect::<Vec<_>>(),
                    vec![3..7, 70..72, 200..201]
                );
            }

            /// Adjacent runs merge; an empty bitmap yields nothing.
            #[test]
            fn ranges_merges_adjacent() {
                let mut bitmap = $new;

                assert_eq!(bitmap.ranges().count(), 0);

                bitmap.set(10..10 + 5);
                bitmap.set(15..15 + 5);

                assert_eq!(bitmap.ranges().collect::<Vec<_>>(), vec![10..20]);
            }

            /// `first_set` finds set bits at or after the offset.
            #[test]
            fn first_set_scans_forward() {
                let mut bitmap = $new;

                for bit in [0, 1, 10, 42, 80, 300] {
                    bitmap.set(bit);
                }

                assert_eq!(bitmap.first_set(0..), Some(0));
                assert_eq!(bitmap.first_set(1..), Some(1));
                assert_eq!(bitmap.first_set(2..), Some(10));
                assert_eq!(bitmap.first_set(11..), Some(42));
                assert_eq!(bitmap.first_set(43..), Some(80));
                assert_eq!(bitmap.first_set(81..), Some(300));
                assert_eq!(bitmap.first_set(300..), Some(300));
                assert_eq!(bitmap.first_set(301..), None);
            }

            /// `first_unset` finds clear bits, and reports the next free bit past the end.
            #[test]
            fn first_unset_scans_forward() {
                let mut bitmap = $new;

                bitmap.set(..300);

                for bit in [0, 1, 10, 42, 80] {
                    bitmap.unset(bit);
                }

                assert_eq!(bitmap.first_unset(0..), Some(0));
                assert_eq!(bitmap.first_unset(1..), Some(1));
                assert_eq!(bitmap.first_unset(2..), Some(10));
                assert_eq!(bitmap.first_unset(11..), Some(42));
                assert_eq!(bitmap.first_unset(43..), Some(80));

                // From 81 up to 300 everything is set. `first_unset` is a pure
                // bounded search, so the answer is bit 300 for the fixed
                // flavours (which are longer) and `None` for the growable ones
                // (whose length stops at 300).
                match bitmap.first_unset(81..) {
                    Some(answer) => {
                        assert!(answer >= 300, "expected an answer past the set run, got {answer}");
                        assert!(!bitmap.get(answer));
                    }
                    None => assert_eq!(bitmap.len(), 300, "only a bitmap ending at 300 runs out"),
                }

                // Past the end there is nothing to search.
                assert_eq!(bitmap.first_unset(bitmap.len() + 5..), None);
            }

            /// A bounded search stays inside its window.
            #[test]
            fn first_set_and_unset_respect_bounds() {
                let mut bitmap = $new;

                bitmap.set(..64);
                bitmap.set(100);

                // `first_set` must not look past the window's end
                assert_eq!(bitmap.first_set(64..100), None);
                assert_eq!(bitmap.first_set(64..101), Some(100));
                assert_eq!(bitmap.first_set(..64), Some(0));

                // `first_unset` likewise: 0..64 is entirely set
                assert_eq!(bitmap.first_unset(..64), None);
                assert_eq!(bitmap.first_unset(..65), Some(64));
                assert_eq!(bitmap.first_unset(10..20), None);
            }

            /// `set(..)` and `unset(..)` cover exactly the bits that exist,
            /// replacing the old `fill`/`clear` pair.
            #[test]
            fn set_and_unset_everything() {
                let mut bitmap = $new;

                bitmap.set(200); // establish a length for the growable flavours

                let len = bitmap.len();

                bitmap.set(..);

                assert_eq!(bitmap.count_ones(), len);
                assert_eq!(bitmap.count_zeros(), 0);
                assert!(bitmap.is_set(..));
                assert_eq!(bitmap.len(), len, "set(..) must not change len");

                bitmap.unset(..);

                assert_eq!(bitmap.count_ones(), 0);
                assert_eq!(bitmap.count_zeros(), len);
                assert!(bitmap.is_unset(..));
                assert_eq!(bitmap.len(), len, "unset(..) must not change len");
            }

            /// Every index shape addresses the same bits.
            #[test]
            fn index_shapes_agree() {
                let reference = {
                    let mut bitmap = $new;
                    bitmap.set(10..20);
                    bitmap
                };

                // `a..b`, `a..=b-1` and repeated single bits must all agree
                let mut inclusive = $new;
                inclusive.set(10..=19);

                let mut singles = $new;
                for bit in 10..20 {
                    singles.set(bit);
                }

                assert_eq!(inclusive.iter().collect::<Vec<_>>(), reference.iter().collect::<Vec<_>>());
                assert_eq!(singles.iter().collect::<Vec<_>>(), reference.iter().collect::<Vec<_>>());

                // `..b` and `0..b`
                let mut to = $new;
                to.set(..20);

                let mut from_zero = $new;
                from_zero.set(0..20);

                assert_eq!(to.iter().collect::<Vec<_>>(), from_zero.iter().collect::<Vec<_>>());

                // `..=b` is one wider than `..b`
                let mut to_inclusive = $new;
                to_inclusive.set(..=19);

                assert_eq!(
                    to_inclusive.iter().collect::<Vec<_>>(),
                    from_zero.iter().collect::<Vec<_>>()
                );

                // `a..` reaches the end and no further
                let mut from = reference.clone();
                from.unset(15..);

                assert_eq!(from.count_ones(), 5);
                assert_eq!(from.len(), reference.len(), "`a..` must not change len");
            }

            /// `iter_ones`/`iter_zeros` agree with a bit-by-bit walk.
            #[test]
            fn iter_ones_and_zeros_match_iter() {
                let mut bitmap = $new;

                bitmap.set(3);
                bitmap.set(64);
                bitmap.set(100..110);

                let expected_ones: Vec<usize> = bitmap
                    .iter()
                    .enumerate()
                    .filter_map(|(bit, set)| set.then_some(bit))
                    .collect();
                let expected_zeros: Vec<usize> = bitmap
                    .iter()
                    .enumerate()
                    .filter_map(|(bit, set)| (!set).then_some(bit))
                    .collect();

                assert_eq!(bitmap.iter_ones().collect::<Vec<_>>(), expected_ones);
                assert_eq!(bitmap.iter_zeros().collect::<Vec<_>>(), expected_zeros);

                // The two partition the bitmap exactly
                assert_eq!(bitmap.iter_ones().count(), bitmap.count_ones());
                assert_eq!(bitmap.iter_zeros().count(), bitmap.count_zeros());
            }

            /// Set predicates agree with the definitions.
            #[test]
            fn set_predicates() {
                let mut a = $new;
                let mut b = $new;

                a.set(10..20);
                b.set(30..40);

                assert!(a.is_disjoint(&b));
                assert!(!a.is_subset(&b));

                let mut overlap = $new;
                overlap.set(12..15);

                assert!(!a.is_disjoint(&overlap));
                assert!(overlap.is_subset(&a));
                assert!(a.is_superset(&overlap));
                assert!(!a.is_subset(&overlap));

                // Every bitmap is its own subset and superset
                assert!(a.is_subset(&a));
                assert!(a.is_superset(&a));

                // An empty selection is disjoint from and a subset of everything
                let empty = $new;

                assert!(empty.is_disjoint(&a));
                assert!(empty.is_subset(&a));
            }

            /// Range predicates agree with checking each bit.
            #[test]
            fn range_predicates_match_individual() {
                for (start, len) in RANGES {
                    let mut bitmap = $new;

                    bitmap.set(start..start + len);

                    for (probe_start, probe_len) in RANGES {
                        let all_set = (0..probe_len).all(|i| bitmap.get(probe_start + i));
                        let all_unset = (0..probe_len).all(|i| !bitmap.get(probe_start + i));

                        assert_eq!(
                            bitmap.is_set(probe_start..probe_start + probe_len),
                            all_set,
                            "is_range_set({probe_start}, {probe_len}) after set_range({start}, {len})"
                        );
                        assert_eq!(
                            bitmap.is_unset(probe_start..probe_start + probe_len),
                            all_unset,
                            "is_range_unset({probe_start}, {probe_len}) after set_range({start}, {len})"
                        );
                    }
                }
            }

            /// Setting a pattern and punching holes in it leaves the rest intact.
            #[test]
            fn partial_patterns_are_preserved() {
                let mut bitmap = $new;

                for bit in (0..100).step_by(2) {
                    bitmap.set(bit);
                }

                bitmap.set(25..25 + 10);

                for bit in 25..35 {
                    assert!(bitmap.get(bit), "bit {bit} after set_range");
                }

                bitmap.unset(30..30 + 10);

                for bit in 30..40 {
                    assert!(!bitmap.get(bit), "bit {bit} after unset_range");
                }

                for bit in (0..25).step_by(2) {
                    assert!(bitmap.get(bit), "pattern bit {bit} should survive");
                }
                for bit in (40..100).step_by(2) {
                    assert!(bitmap.get(bit), "pattern bit {bit} should survive");
                }
            }
        }
    };
}

/// Behaviour specific to the bitmaps that grow on demand.
macro_rules! growable_suite {
    ($name:ident, $ty:ty) => {
        mod $name {
            use super::*;

            /// A fresh bitmap is empty and holds no allocation.
            #[test]
            fn starts_empty() {
                let bitmap = <$ty>::new();

                assert_eq!(bitmap.len(), 0);
                assert_eq!(bitmap.capacity(), 0);
                assert_eq!(bitmap.count(), 0);
                assert!(bitmap.is_empty());
                assert_eq!(bitmap.count_ones(), 0);
                assert_eq!(bitmap.count_zeros(), 0);
                assert_eq!(bitmap.iter().count(), 0);
            }

            /// `set` extends `len` to exactly one past the bit that was set.
            #[test]
            fn set_grows_len_exactly() {
                let mut bitmap = <$ty>::new();

                bitmap.set(10);

                assert_eq!(bitmap.len(), 11);
                assert_eq!(bitmap.count(), 1);
                assert!(bitmap.get(10));

                // Setting a lower bit must not shrink anything
                bitmap.set(3);

                assert_eq!(bitmap.len(), 11);
                assert!(bitmap.get(3));

                bitmap.set(30);

                assert_eq!(bitmap.len(), 31);
                assert_eq!(bitmap.count(), 1);

                bitmap.set(64);

                assert_eq!(bitmap.len(), 65);
                assert_eq!(bitmap.count(), 2);

                bitmap.set(1000);

                assert_eq!(bitmap.len(), 1001);
                assert!(bitmap.get(1000));
                assert!(bitmap.get(10), "earlier bits must survive the regrow");
            }

            /// `set_range` extends `len` to the end of the range, not one past it.
            #[test]
            fn set_range_grows_len_exactly() {
                let mut bitmap = <$ty>::new();

                bitmap.set(100..100 + 50);

                assert_eq!(bitmap.len(), 150);
                assert_eq!(bitmap.count_ones(), 50);

                for bit in 100..150 {
                    assert!(bitmap.get(bit));
                }

                // Exactly one block's worth must not over-allocate
                let mut bitmap = <$ty>::new();

                bitmap.set(..64);

                assert_eq!(bitmap.len(), 64);
                assert_eq!(bitmap.count(), 1, "64 bits must not need a second block");
            }

            /// `with_capacity` allocates without adding bits.
            #[test]
            fn with_capacity_reserves_only() {
                let bitmap = <$ty>::with_capacity(100);

                assert_eq!(bitmap.len(), 0);
                assert!(bitmap.is_empty());
                assert!(bitmap.capacity() >= 100);
                assert_eq!(bitmap.count(), 2);

                let empty = <$ty>::with_capacity(0);

                assert_eq!(empty.count(), 0);
                assert_eq!(empty.capacity(), 0);
            }

            /// `reserve` grows capacity but never `len`.
            #[test]
            fn reserve_does_not_change_len() {
                let mut bitmap = <$ty>::new();

                bitmap.set(5);
                bitmap.reserve(500);

                assert_eq!(bitmap.len(), 6);
                assert!(bitmap.capacity() >= 500);
                assert!(bitmap.get(5));
            }

            /// `resize` grows with clear bits and shrinks by discarding.
            #[test]
            fn resize_grows_and_shrinks() {
                let mut bitmap = <$ty>::new();

                bitmap.set(..100);
                bitmap.resize(200);

                assert_eq!(bitmap.len(), 200);
                assert_eq!(bitmap.count_ones(), 100, "grown bits must be clear");

                bitmap.resize(50);

                assert_eq!(bitmap.len(), 50);
                assert_eq!(bitmap.count_ones(), 50);

                // Growing back must not resurrect the discarded bits
                bitmap.resize(200);

                assert_eq!(bitmap.count_ones(), 50);
                assert!(!bitmap.get(60));
            }

            /// `truncate` clears the tail, preserving the invariant.
            #[test]
            fn truncate_clears_the_tail() {
                let mut bitmap = <$ty>::new();

                bitmap.set(..200);
                bitmap.truncate(70);

                assert_eq!(bitmap.len(), 70);

                // `count_ones` reads the raw blocks, so this is the check that
                // the discarded bits are really gone rather than merely hidden.
                assert_eq!(bitmap.count_ones(), 70);

                // Truncating upward is a no-op
                bitmap.truncate(1000);

                assert_eq!(bitmap.len(), 70);

                bitmap.truncate(0);

                assert_eq!(bitmap.len(), 0);
                assert_eq!(bitmap.count_ones(), 0);
            }

            /// `push` and `pop` behave like a bit stack.
            #[test]
            fn push_and_pop() {
                let mut bitmap = <$ty>::new();

                assert_eq!(bitmap.pop(), None);

                let pattern = [true, false, true, true, false];

                for value in pattern {
                    bitmap.push(value);
                }

                assert_eq!(bitmap.len(), pattern.len());
                assert_eq!(bitmap.iter().collect::<Vec<_>>(), pattern.to_vec());

                for value in pattern.iter().rev() {
                    assert_eq!(bitmap.pop(), Some(*value));
                }

                assert_eq!(bitmap.len(), 0);
                assert_eq!(bitmap.pop(), None);
            }

            /// A popped bit must not linger in the blocks and reappear.
            #[test]
            fn pop_clears_the_bit() {
                let mut bitmap = <$ty>::new();

                bitmap.push(true);

                assert_eq!(bitmap.pop(), Some(true));

                bitmap.push(false);

                assert!(!bitmap.get(0));
                assert_eq!(bitmap.count_ones(), 0);
            }

            /// `unset` past the end is a no-op rather than a panic or a grow.
            #[test]
            fn unset_past_the_end_is_a_noop() {
                let mut bitmap = <$ty>::new();

                bitmap.unset(1000);
                bitmap.unset(1000..1000 + 10);

                assert_eq!(bitmap.len(), 0);
                assert_eq!(bitmap.count(), 0);
            }

            /// Equality compares contents, not allocations.
            #[test]
            fn equality_ignores_capacity() {
                let mut compact = <$ty>::new();
                let mut roomy = <$ty>::with_capacity(4096);

                compact.set(10..10 + 20);
                roomy.set(10..10 + 20);

                assert_eq!(compact, roomy);
                assert_ne!(compact.count(), roomy.count());

                roomy.set(500);

                assert_ne!(compact, roomy);
            }

            /// Collecting from an iterator of bits round-trips.
            #[test]
            fn from_iter_round_trips() {
                let pattern = [true, false, true, true, false, false, true];
                let bitmap: $ty = pattern.iter().copied().collect();

                assert_eq!(bitmap.len(), pattern.len());
                assert_eq!(bitmap.iter().collect::<Vec<_>>(), pattern.to_vec());
            }
        }
    };
}

/// Behaviour specific to the bitmaps that cannot grow.
macro_rules! fixed_suite {
    ($name:ident, $new:expr, $bits:expr) => {
        mod $name {
            use super::*;

            /// A fixed bitmap's length is its capacity, from the start.
            #[test]
            fn len_equals_capacity() {
                let bitmap = $new;

                assert_eq!(bitmap.len(), $bits);
                assert_eq!(bitmap.len(), bitmap.capacity());
                assert_eq!(bitmap.count_zeros(), $bits);
                assert!(!bitmap.is_empty());
            }

            /// The last valid bit is addressable.
            #[test]
            fn last_bit_is_addressable() {
                let mut bitmap = $new;

                bitmap.set($bits - 1);

                assert!(bitmap.get($bits - 1));
                assert_eq!(bitmap.count_ones(), 1);
            }

            #[test]
            #[should_panic(expected = "out of bounds")]
            fn set_past_the_end_panics() {
                let mut bitmap = $new;

                bitmap.set($bits);
            }

            #[test]
            #[should_panic(expected = "out of bounds")]
            fn set_range_past_the_end_panics() {
                let mut bitmap = $new;

                bitmap.set($bits - 1..$bits - 1 + 2);
            }

            /// The fallible setters report instead of panicking.
            #[test]
            fn try_set_reports_out_of_bounds() {
                use $crate::ranged_bitmap::BitError;

                let mut bitmap = $new;

                assert_eq!(bitmap.try_set($bits - 1), Ok(()));
                assert_eq!(bitmap.try_set($bits), Err(BitError::OutOfBounds));

                assert_eq!(bitmap.try_set(0..0 + $bits), Ok(()));
                assert_eq!(bitmap.try_set(1..1 + $bits), Err(BitError::OutOfBounds));

                // A zero-length range past the end is still fine
                assert_eq!(bitmap.try_set($bits + 10..$bits + 10 + 0), Ok(()));
            }
        }
    };
}

shared_suite!(shared_vec, BitmapVec::new());
shared_suite!(shared_smallvec, SmallBitmapVec::<4>::new());
shared_suite!(shared_array, BitmapArray::<8>::new());

growable_suite!(growable_vec, BitmapVec);
growable_suite!(growable_smallvec, SmallBitmapVec<4>);

fixed_suite!(
    fixed_array,
    BitmapArray::<8>::new(),
    8 * usize::BITS as usize
);

/// `BitmapArray::filled` is the one constructor the suites do not exercise.
#[test]
fn array_filled_starts_full() {
    let bitmap = BitmapArray::<2>::filled();

    assert_eq!(bitmap.count_ones(), bitmap.len());
    assert_eq!(bitmap.count_zeros(), 0);
    assert!(bitmap.is_set(..));

    // A full fixed bitmap has no free bit and nowhere to grow into.
    assert_eq!(bitmap.first_unset(..), None);
    assert_eq!(bitmap.next_free(), None);
}

/// The `fixed_bitmap!` / `small_bitmap!` wrappers size in bits, not blocks.
mod wrapper_macros {
    use crate::{fixed_bitmap, small_bitmap};

    fixed_bitmap!(Fixed<256>);
    small_bitmap!(Small<256>);

    #[test]
    fn fixed_wrapper_sizes_in_bits() {
        let mut bitmap = Fixed::new();

        assert_eq!(bitmap.len(), 256);
        assert_eq!(bitmap.count(), 256 / usize::BITS as usize);

        bitmap.set(10);
        bitmap.set(50..50 + 100);

        assert!(bitmap.get(10));
        assert!(bitmap.is_set(50..50 + 100));
        assert_eq!(bitmap.count_ones(), 101);
    }

    /// A bit count that is not a whole number of blocks rounds up.
    #[test]
    fn fixed_wrapper_rounds_up_to_whole_blocks() {
        fixed_bitmap!(Odd<100>);

        let bitmap = Odd::new();

        assert_eq!(bitmap.count(), 2);
        assert_eq!(bitmap.len(), 2 * usize::BITS as usize);
    }

    /// The small wrapper sizes *inline storage*; the bitmap still starts empty.
    #[test]
    fn small_wrapper_sizes_inline_storage() {
        let mut bitmap = Small::new();

        assert_eq!(bitmap.len(), 0);
        assert!(bitmap.is_empty());

        bitmap.set(10);
        bitmap.set(50..50 + 100);

        assert!(bitmap.get(10));
        assert!(bitmap.is_set(50..50 + 100));
        assert_eq!(bitmap.count_ones(), 101);
        assert_eq!(bitmap.len(), 150);

        // Still grows past its inline capacity
        bitmap.set(1000);

        assert_eq!(bitmap.len(), 1001);
        assert!(bitmap.get(1000));
    }
}

/// `Bits`/`BitsMut` borrow rather than own, so they get their own tests
/// instead of being forced through the value-producing suite macros.
mod views {
    use super::*;

    #[test]
    fn view_len_is_the_slice_capacity() {
        let blocks = [0usize; 2];
        let view = Bits::new(&blocks);

        assert_eq!(view.len(), 2 * usize::BITS as usize);
        assert_eq!(view.len(), view.capacity());
        assert_eq!(view.count(), 2);
    }

    #[test]
    fn mutable_view_writes_through() {
        let mut blocks = [0usize; 2];

        {
            let view = Bits::new_mut(&mut blocks);

            view.set(10..10 + 5);
            view.set(100);
        }

        // The writes landed in the caller's slice.
        assert_eq!(blocks[0].count_ones(), 5);
        assert_eq!(blocks[1].count_ones(), 1);

        let view = Bits::new(&blocks);

        assert_eq!(view.count_ones(), 6);
        assert_eq!(view.ranges().collect::<Vec<_>>(), vec![10..15, 100..101]);
    }

    #[test]
    fn view_reads_agree_with_owned_bitmap() {
        let mut owned = BitmapArray::<2>::new();

        owned.set(10..10 + 50);

        let view = Bits::new(owned.as_slice());

        assert_eq!(view.count_ones(), owned.count_ones());
        assert_eq!(view.len(), owned.len());
        assert_eq!(
            view.iter().collect::<Vec<_>>(),
            owned.iter().collect::<Vec<_>>()
        );
    }

    #[test]
    fn empty_view_is_well_defined() {
        let view = Bits::new(&[]);

        assert_eq!(view.len(), 0);
        assert!(view.is_empty());
        assert_eq!(view.count_ones(), 0);
        assert_eq!(view.count_zeros(), 0);
        // Both searches have nothing to look at, so both come back empty.
        assert_eq!(view.first_set(..), None);
        assert_eq!(view.first_unset(..), None);
        assert_eq!(view.iter().count(), 0);
        assert_eq!(view.ranges().count(), 0);
    }
}

/// A naive `Vec<bool>` bitmap, used as the reference model.
///
/// Every method mirrors the container contract as documented, written the
/// obvious slow way so the two are unlikely to be wrong in the same direction.
#[derive(Clone, Debug)]
struct Naive {
    bits: Vec<bool>,
}

impl Naive {
    fn new() -> Self {
        Self { bits: Vec::new() }
    }

    fn len(&self) -> usize {
        self.bits.len()
    }

    fn grow_to(&mut self, len: usize) {
        if len > self.bits.len() {
            self.bits.resize(len, false);
        }
    }

    fn set(&mut self, bit: usize) {
        self.grow_to(bit + 1);
        self.bits[bit] = true;
    }

    fn set_range(&mut self, start: usize, len: usize) {
        if len == 0 {
            return;
        }

        self.grow_to(start + len);

        for bit in start..start + len {
            self.bits[bit] = true;
        }
    }

    fn unset(&mut self, bit: usize) {
        if bit < self.bits.len() {
            self.bits[bit] = false;
        }
    }

    fn unset_range(&mut self, start: usize, len: usize) {
        for bit in start..(start + len).min(self.bits.len()) {
            self.bits[bit] = false;
        }
    }

    fn fill(&mut self) {
        self.bits.iter_mut().for_each(|bit| *bit = true);
    }

    fn clear(&mut self) {
        self.bits.iter_mut().for_each(|bit| *bit = false);
    }

    fn truncate(&mut self, len: usize) {
        self.bits.truncate(len);
    }

    fn resize(&mut self, len: usize) {
        self.bits.resize(len, false);
    }

    fn push(&mut self, value: bool) {
        self.bits.push(value);
    }

    fn pop(&mut self) -> Option<bool> {
        self.bits.pop()
    }

    fn get(&self, bit: usize) -> bool {
        self.bits.get(bit).copied().unwrap_or(false)
    }

    fn count_ones(&self) -> usize {
        self.bits.iter().filter(|bit| **bit).count()
    }

    fn count_zeros(&self) -> usize {
        self.bits.iter().filter(|bit| !**bit).count()
    }

    fn iter_range(&self, start: usize, len: usize) -> Vec<bool> {
        (start..start + len).map(|bit| self.get(bit)).collect()
    }

    fn ranges(&self) -> Vec<std::ops::Range<usize>> {
        let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
        let mut start = None;

        for (bit, set) in self.bits.iter().enumerate() {
            match (set, start) {
                (true, None) => start = Some(bit),
                (false, Some(from)) => {
                    runs.push(from..bit);
                    start = None;
                }
                _ => {}
            }
        }

        if let Some(from) = start {
            runs.push(from..self.bits.len());
        }

        runs
    }

    fn is_range_set(&self, start: usize, len: usize) -> bool {
        if len == 0 {
            return true;
        }

        if start + len > self.bits.len() {
            return false;
        }

        self.bits[start..start + len].iter().all(|bit| *bit)
    }

    fn is_range_unset(&self, start: usize, len: usize) -> bool {
        if len == 0 || start >= self.bits.len() {
            return true;
        }

        let end = (start + len).min(self.bits.len());

        self.bits[start..end].iter().all(|bit| !*bit)
    }

    /// A plain bounded search, matching the container contract.
    fn first_set(&self, start: usize, end: usize) -> Option<usize> {
        (start..end.min(self.bits.len())).find(|bit| self.bits[*bit])
    }

    /// A plain bounded search — `None` when the window is entirely set.
    fn first_unset(&self, start: usize, end: usize) -> Option<usize> {
        (start..end.min(self.bits.len())).find(|bit| !self.bits[*bit])
    }

    /// The first clear bit, or the first bit past the end if all are set.
    fn next_free(&self) -> usize {
        self.first_unset(0, self.bits.len())
            .unwrap_or(self.bits.len())
    }

    fn iter_ones(&self) -> Vec<usize> {
        (0..self.bits.len()).filter(|bit| self.bits[*bit]).collect()
    }

    fn iter_zeros(&self) -> Vec<usize> {
        (0..self.bits.len())
            .filter(|bit| !self.bits[*bit])
            .collect()
    }

    fn is_disjoint(&self, other: &Self) -> bool {
        self.bits
            .iter()
            .zip(&other.bits)
            .all(|(ours, theirs)| !(*ours && *theirs))
    }

    fn is_subset(&self, other: &Self) -> bool {
        self.bits
            .iter()
            .enumerate()
            .all(|(bit, set)| !set || other.get(bit))
    }

    /// Set operations, each with the documented result length: union and
    /// symmetric difference take the max, intersection the min, difference the
    /// left-hand length.
    fn combine(&self, other: &Self, len: usize, op: fn(bool, bool) -> bool) -> Self {
        Self {
            bits: (0..len)
                .map(|bit| op(self.get(bit), other.get(bit)))
                .collect(),
        }
    }

    fn union(&self, other: &Self) -> Self {
        self.combine(other, self.len().max(other.len()), |a, b| a || b)
    }

    fn intersection(&self, other: &Self) -> Self {
        self.combine(other, self.len().min(other.len()), |a, b| a && b)
    }

    fn difference(&self, other: &Self) -> Self {
        self.combine(other, self.len(), |a, b| a && !b)
    }

    fn symmetric_difference(&self, other: &Self) -> Self {
        self.combine(other, self.len().max(other.len()), |a, b| a != b)
    }
}

/// A tiny xorshift64 generator, so the oracle needs no dependency.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;

        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }
}

/// Drive a container and the naive model through the same random operations,
/// comparing every observable after each one.
macro_rules! oracle {
    ($name:ident, $ty:ty) => {
        #[test]
        fn $name() {
            let mut rng = Rng(0x2545_F491_4F6C_DD1D);

            for round in 0..150 {
                let mut real = <$ty>::new();
                let mut model = Naive::new();

                for step in 0..60 {
                    // Bias toward small positions so ranges overlap often,
                    // with occasional jumps well past the current end.
                    let bit = if rng.below(8) == 0 {
                        rng.below(2000)
                    } else {
                        rng.below(300)
                    };
                    let len = rng.below(150);
                    let op = rng.below(11);
                    let context = format!("round {round}, step {step}, op {op}({bit}, {len})");

                    match op {
                        0 => {
                            real.set(bit);
                            model.set(bit);
                        }
                        1 => {
                            real.set(bit..bit + len);
                            model.set_range(bit, len);
                        }
                        2 => {
                            real.unset(bit);
                            model.unset(bit);
                        }
                        3 => {
                            real.unset(bit..bit + len);
                            model.unset_range(bit, len);
                        }
                        4 => {
                            real.truncate(bit);
                            model.truncate(bit);
                        }
                        5 => {
                            real.resize(bit);
                            model.resize(bit);
                        }
                        6 => {
                            let value = rng.below(2) == 1;

                            real.push(value);
                            model.push(value);
                        }
                        7 => {
                            assert_eq!(real.pop(), model.pop(), "pop: {context}");
                        }
                        8 => {
                            real.set(..);
                            model.fill();
                        }
                        9 => {
                            real.unset(..);
                            model.clear();
                        }
                        _ => {
                            real.reserve(bit);
                        }
                    }

                    // Sizing
                    assert_eq!(real.len(), model.len(), "len: {context}");
                    assert_eq!(real.is_empty(), model.len() == 0, "is_empty: {context}");
                    assert!(real.len() <= real.capacity(), "len <= capacity: {context}");
                    assert_eq!(
                        real.capacity(),
                        real.count() * usize::BITS as usize,
                        "capacity is derived: {context}"
                    );

                    // Counts. `count_ones` reads the raw blocks, so this also
                    // checks that no stale bit survives past `len`.
                    assert_eq!(
                        real.count_ones(),
                        model.count_ones(),
                        "count_ones: {context}"
                    );
                    assert_eq!(
                        real.count_zeros(),
                        model.count_zeros(),
                        "count_zeros: {context}"
                    );

                    // Contents
                    assert_eq!(
                        real.iter().collect::<Vec<_>>(),
                        model.bits,
                        "iter: {context}"
                    );
                    assert_eq!(
                        real.ranges().collect::<Vec<_>>(),
                        model.ranges(),
                        "ranges: {context}"
                    );

                    // Position iterators
                    assert_eq!(
                        real.iter_ones().collect::<Vec<_>>(),
                        model.iter_ones(),
                        "iter_ones: {context}"
                    );
                    assert_eq!(
                        real.iter_zeros().collect::<Vec<_>>(),
                        model.iter_zeros(),
                        "iter_zeros: {context}"
                    );
                    assert_eq!(real.next_free(), model.next_free(), "next_free: {context}");

                    // Iterator traits round-trip through the same bits
                    assert_eq!(
                        (&real).into_iter().collect::<Vec<_>>(),
                        model.bits,
                        "IntoIterator for &T: {context}"
                    );
                    assert_eq!(
                        real.clone().into_iter().collect::<Vec<_>>(),
                        model.bits,
                        "IntoIterator for T: {context}"
                    );
                    assert_eq!(
                        model.bits.iter().copied().collect::<$ty>(),
                        real,
                        "FromIterator: {context}"
                    );

                    // Probes, including deliberately past the end
                    for probe in [0, 1, 63, 64, 65, 127, 200, model.len(), model.len() + 7] {
                        assert_eq!(real.get(probe), model.get(probe), "get({probe}): {context}");

                        for probe_len in [0, 1, 5, 64, 130] {
                            let end = probe + probe_len;

                            assert_eq!(
                                real.is_set(probe..end),
                                model.is_range_set(probe, probe_len),
                                "is_set({probe}..{end}): {context}"
                            );
                            assert_eq!(
                                real.is_unset(probe..end),
                                model.is_range_unset(probe, probe_len),
                                "is_unset({probe}..{end}): {context}"
                            );
                            assert_eq!(
                                real.iter_range(probe..end).collect::<Vec<_>>(),
                                model.iter_range(probe, probe_len),
                                "iter_range({probe}..{end}): {context}"
                            );
                            assert_eq!(
                                real.first_set(probe..end),
                                model.first_set(probe, end),
                                "first_set({probe}..{end}): {context}"
                            );
                            assert_eq!(
                                real.first_unset(probe..end),
                                model.first_unset(probe, end),
                                "first_unset({probe}..{end}): {context}"
                            );
                        }

                        // Open-ended forms reach exactly to `len`
                        assert_eq!(
                            real.first_set(probe..),
                            model.first_set(probe, model.len()),
                            "first_set({probe}..): {context}"
                        );
                        assert_eq!(
                            real.first_unset(probe..),
                            model.first_unset(probe, model.len()),
                            "first_unset({probe}..): {context}"
                        );
                    }

                    // Set operations against a second, independently shaped
                    // bitmap — the case where the two lengths differ is exactly
                    // what the result-length rules are about.
                    let (other, other_model) = {
                        let mut real = <$ty>::new();
                        let mut model = Naive::new();
                        let start = rng.below(200);
                        let span = rng.below(200);

                        real.set(start..start + span);
                        model.set_range(start, span);
                        real.resize(rng.below(400));
                        model.resize(real.len());

                        (real, model)
                    };

                    for (name, got, want) in [
                        ("union", real.union(&other), model.union(&other_model)),
                        (
                            "intersection",
                            real.intersection(&other),
                            model.intersection(&other_model),
                        ),
                        (
                            "difference",
                            real.difference(&other),
                            model.difference(&other_model),
                        ),
                        (
                            "symmetric_difference",
                            real.symmetric_difference(&other),
                            model.symmetric_difference(&other_model),
                        ),
                    ] {
                        assert_eq!(got.len(), want.len(), "{name} len: {context}");
                        assert_eq!(
                            got.iter().collect::<Vec<_>>(),
                            want.bits,
                            "{name} contents: {context}"
                        );
                        // The invariant must survive: `count_ones` reads raw
                        // blocks, so a stale bit past `len` shows up here.
                        assert_eq!(
                            got.count_ones(),
                            want.count_ones(),
                            "{name} count_ones: {context}"
                        );
                    }

                    // The operators must agree with the inherent methods
                    assert_eq!(&real | &other, real.union(&other), "|: {context}");
                    assert_eq!(&real & &other, real.intersection(&other), "&: {context}");
                    assert_eq!(
                        &real ^ &other,
                        real.symmetric_difference(&other),
                        "^: {context}"
                    );
                    assert_eq!(&real - &other, real.difference(&other), "-: {context}");

                    // ...and the assigning forms with the owning ones
                    let mut assigned = real.clone();
                    assigned |= &other;
                    assert_eq!(assigned, real.union(&other), "|=: {context}");

                    let mut assigned = real.clone();
                    assigned &= &other;
                    assert_eq!(assigned, real.intersection(&other), "&=: {context}");

                    assert_eq!(
                        real.is_disjoint(&other),
                        model.is_disjoint(&other_model),
                        "is_disjoint: {context}"
                    );
                    assert_eq!(
                        real.is_subset(&other),
                        model.is_subset(&other_model),
                        "is_subset: {context}"
                    );
                }
            }
        }
    };
}

oracle!(oracle_vec, BitmapVec);
oracle!(oracle_smallvec, SmallBitmapVec<2>);
