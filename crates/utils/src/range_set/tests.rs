//! Tests. The property tests check every operation against a plain
//! `[bool; 256]` oracle over `u8`, which is small enough to compare
//! exhaustively.

use std::collections::Bound;
use super::{RangeSet, Set, RangeSetRef};
use smallvec::SmallVec;
use crate::RangeSet2;
// ---------------------------------------------------------------------------
// oracle
// ---------------------------------------------------------------------------

type Bits = [bool; 256];

/// Membership straight from the definition: a value is in the set when an odd
/// number of boundaries are less than or equal to it.
fn oracle(boundaries: &[u8]) -> Bits {
    let mut bits = [false; 256];
    for (value, bit) in bits.iter_mut().enumerate() {
        let below = boundaries.iter().filter(|b| **b as usize <= value).count();
        *bit = below % 2 == 1;
    }
    bits
}

fn bits<const N: usize>(set: &RangeSet<u8, N>) -> Bits {
    let mut result = [false; 256];
    for (value, bit) in result.iter_mut().enumerate() {
        *bit = set.contains(&(value as u8));
    }
    result
}

fn zip(a: &Bits, b: &Bits, f: impl Fn(bool, bool) -> bool) -> Bits {
    let mut result = [false; 256];
    for i in 0..256 {
        result[i] = f(a[i], b[i]);
    }
    result
}

/// Deterministic xorshift, so failures are reproducible without a dev-dep.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// A random strictly sorted boundary list of up to `max` entries.
    fn boundaries(&mut self, max: usize) -> Vec<u8> {
        let count = self.below(max as u64 + 1) as usize;
        let mut values: Vec<u8> = (0..count).map(|_| self.below(256) as u8).collect();
        values.sort_unstable();
        values.dedup();
        values
    }
}

fn set<const N: usize>(boundaries: &[u8]) -> RangeSet<u8, N> {
    RangeSet::new(SmallVec::from_iter(boundaries.iter().copied())).unwrap()
}

fn pairs(count: usize, max: usize, mut f: impl FnMut(Vec<u8>, Vec<u8>)) {
    let mut rng = Rng(0x2545F4914F6CDD1D);
    for _ in 0..count {
        f(rng.boundaries(max), rng.boundaries(max));
    }
}

// ---------------------------------------------------------------------------
// property tests
// ---------------------------------------------------------------------------

#[test]
fn membership_matches_oracle() {
    pairs(200, 8, |a, _| {
        assert_eq!(bits(&set::<2>(&a)), oracle(&a), "boundaries {a:?}");
    });
}

#[test]
fn union_matches_oracle() {
    pairs(300, 8, |a, b| {
        let expected = zip(&oracle(&a), &oracle(&b), |x, y| x | y);
        assert_eq!(bits(&(set::<2>(&a) | set::<2>(&b))), expected, "{a:?} {b:?}");
    });
}

#[test]
fn intersection_matches_oracle() {
    pairs(300, 8, |a, b| {
        let expected = zip(&oracle(&a), &oracle(&b), |x, y| x & y);
        assert_eq!(bits(&(set::<2>(&a) & set::<2>(&b))), expected, "{a:?} {b:?}");
    });
}

#[test]
fn xor_matches_oracle() {
    pairs(300, 8, |a, b| {
        let expected = zip(&oracle(&a), &oracle(&b), |x, y| x ^ y);
        assert_eq!(bits(&(set::<2>(&a) ^ set::<2>(&b))), expected, "{a:?} {b:?}");
    });
}

#[test]
fn difference_matches_oracle() {
    pairs(300, 8, |a, b| {
        let expected = zip(&oracle(&a), &oracle(&b), |x, y| x & !y);
        assert_eq!(bits(&(set::<2>(&a) - set::<2>(&b))), expected, "{a:?} {b:?}");
    });
}

#[test]
fn negation_matches_oracle() {
    pairs(200, 8, |a, _| {
        let mut expected = oracle(&a);
        expected.iter_mut().for_each(|b| *b = !*b);
        assert_eq!(bits(&!set::<2>(&a)), expected, "{a:?}");
        assert_eq!(bits(&!&set::<2>(&a)), expected, "{a:?}");
    });
}

#[test]
fn double_negation_is_identity() {
    pairs(200, 8, |a, _| {
        let s = set::<2>(&a);
        assert_eq!(!!s.clone(), s, "{a:?}");
    });
}

#[test]
fn predicates_match_oracle() {
    pairs(400, 6, |a, b| {
        let (oa, ob) = (oracle(&a), oracle(&b));
        let (sa, sb) = (set::<2>(&a), set::<2>(&b));

        let disjoint = (0..256).all(|i| !(oa[i] && ob[i]));
        assert_eq!(sa.is_disjoint(&sb), disjoint, "disjoint {a:?} {b:?}");
        assert_eq!(sa.intersects(&sb), !disjoint, "intersects {a:?} {b:?}");

        let subset = (0..256).all(|i| !oa[i] || ob[i]);
        assert_eq!(sa.is_subset(&sb), subset, "subset {a:?} {b:?}");
        assert_eq!(sb.is_superset(&sa), subset, "superset {a:?} {b:?}");
    });
}

/// Every operand shape must agree, which is what makes the in-place
/// optimisation in the operator impls safe to rely on.
#[test]
fn operand_shapes_agree() {
    pairs(300, 8, |a, b| {
        macro_rules! check {
            ($op:tt, $assign:tt) => {{
                let (x, y) = (set::<2>(&a), set::<2>(&b));
                let by_value = x.clone() $op y.clone();
                assert_eq!(x.clone() $op &y, by_value, "owned op ref");
                assert_eq!(&x $op y.clone(), by_value, "ref op owned");
                assert_eq!(&x $op &y, by_value, "ref op ref");
                let mut assigned = x.clone();
                assigned $assign y.clone();
                assert_eq!(assigned, by_value, "assign");
            }};
        }
        check!(|, |=);
        check!(&, &=);
        check!(^, ^=);
        check!(-, -=);
    });
}

/// The same operations at a larger inline capacity must produce the same
/// sets — this is what exercises the builder's grow-and-rotate path against
/// its fill-the-gap path.
#[test]
fn inline_capacity_does_not_matter() {
    pairs(300, 12, |a, b| {
        let wide = set::<32>(&a) | set::<32>(&b);
        let narrow = set::<2>(&a) | set::<2>(&b);
        assert_eq!(wide.boundaries(), narrow.boundaries(), "union {a:?} {b:?}");

        let wide = set::<32>(&a) - set::<32>(&b);
        let narrow = set::<2>(&a) - set::<2>(&b);
        assert_eq!(wide.boundaries(), narrow.boundaries(), "diff {a:?} {b:?}");
    });
}

#[test]
fn ranges_round_trip() {
    pairs(200, 10, |a, _| {
        let original = set::<2>(&a);
        let rebuilt: RangeSet<u8> = original.iter().map(|(a, b)| (a.cloned(), b.cloned())).collect();
        assert_eq!(rebuilt, original, "{a:?}");
    });
}

#[test]
fn split_agrees_with_the_original() {
    pairs(300, 8, |a, _| {
        let s = set::<2>(&a);
        let at = a.first().copied().unwrap_or(0).wrapping_add(3);
        let (left, right) = s.split(at);
        for value in 0..=255u8 {
            if value < at {
                assert_eq!(left.contains(&value), s.contains(&value), "{a:?} at {at}");
            } else {
                assert_eq!(right.contains(&value), s.contains(&value), "{a:?} at {at}");
            }
        }
        assert!(
            left.boundaries().iter().all(|b| *b < at),
            "left must be minimal"
        );
        assert!(
            right.boundaries().iter().filter(|b| **b < at).count() <= 1,
            "right must be minimal"
        );
    });
}

// ---------------------------------------------------------------------------
// unit tests
// ---------------------------------------------------------------------------

#[test]
fn smoke() {
    type Test = RangeSet<i64, 4>;
    let x = Test::from(0..10);
    assert!(x.contains(&0));
    assert!(x.contains(&9));
    assert!(!x.contains(&10));

    let y = Test::from(..10);
    let z = Test::from(20..);
    assert!(y.is_disjoint(&z));
    assert!(x.is_subset(&y));
    assert!(Test::all().is_all());
    assert!(Test::empty().is_empty());
    assert_eq!(Test::from(true), Test::all());
    assert_eq!(Test::from(..), Test::all());
}

#[test]
fn empty_range_is_empty() {
    assert!(RangeSet2::from(5..5).is_empty());
    assert!(RangeSet2::from(5..3).is_empty());
    assert!(RangeSet::<u8>::from(..0).is_empty());
}

#[test]
fn new_rejects_unsorted() {
    assert!(RangeSet::<u8, 4>::new(SmallVec::from_iter([1, 3, 2])).is_none());
    assert!(RangeSet::<u8, 4>::new(SmallVec::from_iter([1, 1])).is_none());
    assert!(RangeSet::<u8, 4>::new(SmallVec::from_iter([1, 2, 3])).is_some());
    assert!(RangeSetRef::new(&[1u8, 3, 2]).is_none());
}

#[test]
fn debug_output() {
    let s = RangeSet::<u8, 4>::from(1..4) | RangeSet::from(9..);
    assert_eq!(format!("{s:?}"), "RangeSet{1..4, 9..}");
}

#[test]
fn iter_shapes() {
    let s = RangeSet::<u8, 4>::from(1..4) | RangeSet::from(9..);
    assert_eq!(s.iter().len(), 2);
    let ranges: Vec<_> = s.iter().map(|(a, b)| (a.cloned(), b.cloned())).collect();
    assert!(matches!(ranges[0], (Bound::Included(1), Bound::Excluded(4))));
    assert!(matches!(ranges[1], (Bound::Included(9), Bound::Unbounded)));
}

#[test]
fn cross_capacity_equality() {
    let narrow = RangeSet::<u8, 2>::from(1..4);
    let wide = RangeSet::<u8, 16>::from(1..4);
    assert_eq!(narrow, wide);
    assert_eq!(narrow, wide.as_ref());
}

#[test]
fn borrowed_helpers() {
    assert!(RangeSetRef::<u8>::empty().is_empty());
    let five = 5u8;
    let from_five = RangeSetRef::single(&five);
    assert!(!from_five.contains(&4));
    assert!(from_five.contains(&5));
    assert!(from_five.contains(&255));
    assert!(<&RangeSetRef<u8>>::default().is_empty());
}

#[test]
fn adjacent_ranges_merge() {
    let s = RangeSet::<u8, 4>::from(0..4) | RangeSet::from(4..8);
    assert_eq!(s.boundaries(), &[0, 8]);
}

#[test]
fn char_entries() {
    let s = RangeSet::<char, 2>::from('a'..'z');
    assert!(s.contains(&'q'));
    assert!(!s.contains(&'z'));
    assert!((!s).contains(&'z'));
}

#[test]
fn string_entries() {
    let s = RangeSet::<String, 2>::from("bar".to_owned().."foo".to_owned());
    assert!(s.contains(&"cat".to_owned()));
    assert!(!s.contains(&"zebra".to_owned()));
    assert!(!RangeSet::<String, 2>::empty().is_all());
    assert!(RangeSet::<String, 2>::all().is_all());
}

#[test]
fn split_cases() {
    let cases: Vec<(&[u64], u64, (&[u64], &[u64]))> = vec![
        (&[0, 2], 0, (&[], &[0, 2])),
        (&[0, 2], 2, (&[0], &[])),
        (&[0, 2, 4], 2, (&[0], &[4])),
        (&[0, 2, 4], 4, (&[0, 2], &[4])),
        (&[0, 2, 4, 8], 2, (&[0], &[4, 8])),
        (&[0, 2, 4, 8], 4, (&[0, 2], &[4, 8])),
        (&[0, 2, 4, 8], 3, (&[0, 2], &[4, 8])),
        (&[0, 2, 4, 8], 6, (&[0, 2, 4], &[4, 8])),
    ];
    for (boundaries, at, (left, right)) in cases {
        let s = RangeSetRef::new(boundaries).unwrap();
        let (l, r) = s.split(at);
        assert_eq!((l.boundaries(), r.boundaries()), (left, right), "{boundaries:?} at {at}");
    }
}

#[test]
fn contains_cases() {
    let cases: Vec<(&[u64], u64, bool)> = vec![
        (&[0, 2], 0, true),
        (&[0, 2], 1, true),
        (&[0, 2], 2, false),
        (&[0, 2, 4, 8], 3, false),
        (&[0, 2, 4, 8], 4, true),
    ];
    for (boundaries, value, expected) in cases {
        let s = RangeSetRef::new(boundaries).unwrap();
        assert_eq!(s.contains(&value), expected, "{boundaries:?} {value}");
    }
}