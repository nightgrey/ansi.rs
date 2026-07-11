mod nested;
pub use nested::*;

mod nested_slice;
pub use nested_slice::*;

mod nested_slice_mut;
pub use nested_slice_mut::*;

mod nested_vec;
pub use nested_vec::*;

mod nested_array;
pub use nested_array::*;

pub mod iter;
pub use iter::*;

mod error;
pub use error::*;

#[macro_use]
pub mod macros;

mod index;

pub use index::*;

#[cfg(test)]
mod consistency_tests {
    use super::*;

    // ── empty ──────────────────────────────────────────────────────────
    type NestedVec<T> = super::NestedVec<T, 16, 8>;
    #[test]
    fn empty_is_consistent() {
        let nv: NestedVec<u8> = nested![];
        let nr = NestedArray::<u8, 16, 8>::new();
        assert_eq!(nv.len(), nr.len());
        assert_eq!(nv.is_empty(), nr.is_empty());
        assert!(nv.is_empty());
        assert_eq!(nv.len(), 0);
        assert!(nv.first().is_none());
        assert!(nv.last().is_none());
        assert!(nv.get(0).is_none());
    }

    #[test]
    fn empty_iter_returns_nothing() {
        let nv: NestedVec<u8> = nested![];
        let nr = NestedArray::<u8, 16, 8>::new();
        assert_eq!(nv.iter().count(), 0);
        assert_eq!(nr.iter().count(), 0);
    }

    // ── push_one + extend_one ─────────────────────────────────────────

    #[test]
    fn push_one_then_extend_one_grows_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_one(1);
        nv.extend_one(2);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push_one(1);
        nr.extend_one(2);

        assert_eq!(nv.len(), nr.len());
        assert_eq!(nv.len(), 1);
        assert_eq!(nv.as_slice(), nr.as_slice());
        assert_eq!(&nv[0], &nr[0]);
        assert_eq!(&nv[0], &[1u8, 2]);
    }

    #[test]
    fn extend_one_on_empty_starts_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.extend_one(99);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.extend_one(99);

        assert_eq!(nv.len(), nr.len());
        assert_eq!(nv.len(), 1);
        assert_eq!(&nv[0], &[99]);
        assert_eq!(&nr[0], &[99]);
    }

    // ── push / extend (multi-value) ───────────────────────────────────

    #[test]
    fn push_creates_new_groups() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push([1, 2]);
        nv.push([3]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([1, 2]);
        nr.push([3]);

        assert_eq!(nv.len(), nr.len());
        assert_eq!(nv.len(), 2);
        assert_eq!(nv.as_slice(), nr.as_slice());
        assert_eq!(&nv[0], &[1, 2]);
        assert_eq!(&nv[1], &[3]);
    }

    #[test]
    fn extend_grows_last_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push([1]);
        nv.extend([2, 3]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([1]);
        nr.extend([2, 3]);

        assert_eq!(nv.len(), nr.len());
        assert_eq!(nv.len(), 1);
        assert_eq!(nv.as_slice(), nr.as_slice());
        assert_eq!(&nv[0], &[1, 2, 3]);
    }

    #[test]
    fn extend_on_empty_starts_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.extend([5, 6]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.extend([5, 6]);

        assert_eq!(nv.len(), nr.len());
        assert_eq!(nv.len(), 1);
        assert_eq!(&nv[0], &[5, 6]);
    }

    // ── iteration ─────────────────────────────────────────────────────

    #[test]
    fn multiple_groups_iter_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push([10]);
        nv.push([20, 30]);
        nv.push([40]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([10]);
        nr.push([20, 30]);
        nr.push([40]);

        let nv_groups: Vec<&[u8]> = nv.iter().collect();
        let nr_groups: Vec<&[u8]> = nr.iter().collect();
        assert_eq!(nv_groups, nr_groups);
        assert_eq!(nv_groups, vec![&[10u8] as &[u8], &[20u8, 30], &[40u8]]);
    }

    // ── clear + reuse ─────────────────────────────────────────────────

    #[test]
    fn clear_then_reuse() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push([1, 2, 3]);
        nv.clear();
        nv.push([4]);
        nv.extend_one(5);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([1, 2, 3]);
        nr.clear();
        nr.push([4]);
        nr.extend_one(5);

        assert_eq!(nv.len(), nr.len());
        assert_eq!(nv.len(), 1);
        assert_eq!(&nv[0], &[4, 5]);
        assert_eq!(&nr[0], &[4, 5]);
    }

    // ── NestedSlice roundtrip ─────────────────────────────────────────

    #[test]
    fn as_nested_slice_roundtrip() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push([1, 2]);
        nv.push([3]);

        let ns = nv.as_nested_slice();
        assert_eq!(ns.len(), 2);
        assert_eq!(&ns[0], &[1, 2]);
        assert_eq!(&ns[1], &[3]);

        let nv2: NestedVec<u8> = ns.to_nested_vec();
        assert_eq!(nv, nv2);
    }

    #[test]
    fn nested_raw_as_params_roundtrip() {
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([10, 20]);
        nr.push([30]);
        let ps = nr.as_nested_slice();
        assert_eq!(ps.len(), 2);
        assert_eq!(&ps[0], &[10, 20]);
        assert_eq!(&ps[1], &[30]);

        let nv: NestedVec<u8> = ps.to_nested_vec();
        assert_eq!(nv.len(), 2);
        assert_eq!(&nv[0], &[10, 20]);
        assert_eq!(&nv[1], &[30]);
    }

    // ── bounds checking ───────────────────────────────────────────────

    #[test]
    fn get_out_of_bounds_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_one(1);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push_one(1);

        assert_eq!(nv.len(), nr.len());
        assert!(nv.get(0).is_some());
        assert!(nv.get(1).is_none());
        assert!(nr.get(0).is_some());
        assert!(nr.get(1).is_none());
    }

    // ── from_iter_flat ────────────────────────────────────────────────

    #[test]
    fn from_iter_and_indexing() {
        let nv: NestedVec<u8> = NestedVec::from_iter([[10], [20], [30]]);
        assert_eq!(nv.len(), 3);
        assert_eq!(&nv[0], &[10]);
        assert_eq!(&nv[1], &[20]);
        assert_eq!(&nv[2], &[30]);
        assert_eq!(nv.as_slice(), &[10, 20, 30]);
    }

    // ── index_mut ─────────────────────────────────────────────────────

    #[test]
    fn index_mut_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push([1, 2, 3]);
        nv[0][1] = 99;

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([1, 2, 3]);
        nr[0][1] = 99;

        assert_eq!(&nv[0], &nr[0]);
        assert_eq!(&nv[0], &[1, 99, 3]);
    }

    // ── first / last ──────────────────────────────────────────────────

    #[test]
    fn first_and_last_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        let mut nr = NestedArray::<u8, 16, 8>::new();

        assert!(nv.first().is_none());
        assert!(nr.first().is_none());

        nv.push([1]);
        nv.push([2, 3]);
        nr.push([1]);
        nr.push([2, 3]);

        assert_eq!(nv.first(), nr.first());
        assert_eq!(nv.last(), nr.last());
        assert_eq!(nv.first(), Some(&[1u8] as &[u8]));
        assert_eq!(nv.last(), Some(&[2u8, 3] as &[u8]));
    }

    // ── FromIterator ──────────────────────────────────────────────────

    #[test]
    fn from_iter_array_creates_groups() {
        let nv: NestedVec<u8> = nested![[1, 2], [3, 3], [4, 5]];
        assert_eq!(nv.len(), 3);
        assert_eq!(&nv[0], &[1, 2]);
        assert_eq!(&nv[1], &[3, 3]);
        assert_eq!(&nv[2], &[4, 5]);
    }

    #[test]
    fn from_iter_slice_creates_groups() {
        let nv: NestedVec<u8> = nested![[1u8, 2], [3u8], [4u8, 5, 6]];
        assert_eq!(nv.len(), 3);
        assert_eq!(&nv[0], &[1, 2]);
        assert_eq!(&nv[1], &[3]);
        assert_eq!(&nv[2], &[4, 5, 6]);
    }

    #[test]
    fn nested_macro_flat_literals() {
        let nv: NestedVec<u8> = nested![1, 2, 3];
        assert_eq!(nv.len(), 3);
        assert_eq!(&nv[1], &[2]);
        assert_eq!(nv.as_slice(), &[1, 2, 3]);
    }

    // ── NestedSliceMut ────────────────────────────────────────────────

    #[test]
    fn nested_slice_mut_mutates_in_place() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut view = nv.as_nested_slice_mut();
        assert_eq!(view.len(), 2);
        assert_eq!(&view[0], &[1, 2]);
        view[0][1] = 99;
        view.get_mut(1).unwrap()[0] = 7;
        assert_eq!(&nv[0], &[1, 99]);
        assert_eq!(&nv[1], &[7]);
    }

    #[test]
    fn nested_slice_mut_consistent_across_owners() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([1, 2]);
        nr.push([3]);

        let mut nv_view = nv.as_nested_slice_mut();
        let mut nr_view = nr.as_nested_slice_mut();
        assert_eq!(nv_view, nr_view);

        nv_view[1][0] = 30;
        nr_view[1][0] = 30;
        assert_eq!(
            nv_view.iter().collect::<Vec<_>>(),
            nr_view.iter().collect::<Vec<_>>()
        );
        assert_eq!(&nv[1], &[30]);
        assert_eq!(&nr[1], &[30]);
    }

    #[test]
    fn nested_slice_mut_roundtrip() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut view = nv.as_nested_slice_mut();
        view[1][0] = 30;
        let copy: NestedVec<u8> = view.to_nested_vec();
        assert_eq!(copy, nv);
        assert_eq!(&copy[1], &[30]);
    }

    #[test]
    fn nested_slice_mut_empty_default() {
        let mut view: NestedSliceMut<u8> = NestedSliceMut::default();
        assert!(view.is_empty());
        assert_eq!(view.len(), 0);
        assert!(view.first().is_none());
        assert!(view.last().is_none());
        assert!(view.get_mut(0).is_none());
    }

    // ── pair indexing: (group, element) ───────────────────────────────

    #[test]
    fn pair_indexing() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        assert_eq!(nv.get((0, 1)), Some(&2));
        assert_eq!(nv.get((1, 0)), Some(&3));
        assert!(nv.get((1, 1)).is_none());
        assert!(nv.get((2, 0)).is_none());
        assert_eq!(nv.get_len((0, 1)), Some(1));
        assert_eq!(nv.get_len((1, 1)), None);

        *nv.get_mut((0, 0)).unwrap() = 9;
        assert_eq!(&nv[0], &[9, 2]);

        let mut view = nv.as_nested_slice_mut();
        *view.get_mut((1, 0)).unwrap() = 30;
        assert_eq!(view.get((1, 0)), Some(&30));
        assert_eq!(&nv[1], &[30]);
    }

    // ── range indexing ────────────────────────────────────────────────

    #[test]
    fn range_indexing_mid_collection() {
        let nv: NestedVec<u8> = nested![[1], [2, 3], [4]];
        let mid = nv.get(1..3).unwrap();
        assert_eq!(mid.len(), 2);
        assert_eq!(&mid[0], &[2, 3]);
        assert_eq!(&mid[1], &[4]);
        assert_eq!(nv.get_len(1..3), Some(3));
        assert!(nv.get(1..4).is_none());

        let one = nv.get(1..=1).unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(&one[0], &[2, 3]);
        assert_eq!(nv.get_len(1..=2), Some(3));
        assert!(nv.get(1..=3).is_none());
    }

    #[test]
    fn range_indexing_edge_cases() {
        let empty: NestedVec<u8> = nested![];
        assert_eq!(empty.get(0..0).map(|s| s.len()), Some(0));
        assert_eq!(empty.get_len(0..0), Some(0));
        assert!(empty.get(0..1).is_none());

        let nv: NestedVec<u8> = nested![[1], [2]];
        assert_eq!(nv.get(1..1).map(|s| s.len()), Some(0));
        assert!(nv.get(2..1).is_none());
        assert_eq!(nv.get_len(0..2), Some(2));
        assert!(nv.get_len(2).is_none());
    }

    // ── iter_mut / IntoIterator ───────────────────────────────────────

    #[test]
    fn iter_mut_mutates_groups() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([1, 2]);
        nr.push([3]);

        assert_eq!(nv.iter_mut().len(), 2);
        for group in nv.iter_mut() {
            for val in group.iter_mut() {
                *val += 10;
            }
        }
        for group in &mut nr {
            for val in group.iter_mut() {
                *val += 10;
            }
        }

        assert_eq!(nv.as_slice(), &[11, 12, 13]);
        assert_eq!(nv.as_nested_slice(), nr.as_nested_slice());

        // Through a view, both borrowed and consuming.
        let mut view = nv.as_nested_slice_mut();
        for group in &mut view {
            group[0] = 0;
        }
        for group in view {
            group[group.len() - 1] = 9;
        }
        assert_eq!(nv.as_slice(), &[0, 9, 9]);
    }

    #[test]
    fn into_iterator_by_ref() {
        let nv: NestedVec<u8> = nested![[1], [2, 3]];
        let mut groups = Vec::new();
        for group in &nv {
            groups.push(group);
        }
        assert_eq!(groups, vec![&[1u8] as &[u8], &[2u8, 3]]);
        assert_eq!(nv.as_nested_slice().into_iter().count(), 2);
        assert_eq!((&nv.as_nested_slice()).into_iter().count(), 2);
    }

    // ── truncate / pop ────────────────────────────────────────────────

    #[test]
    fn truncate_and_pop() {
        let mut nv: NestedVec<u8> = nested![[1], [2, 3], [4]];
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.push([1]);
        nr.push([2, 3]);
        nr.push([4]);

        nv.truncate(5); // past the end: no-op
        nr.truncate(5);
        assert_eq!(nv.len(), 3);
        assert_eq!(nr.len(), 3);

        nv.truncate(1);
        nr.truncate(1);
        assert_eq!(nv.len(), 1);
        assert_eq!(nv.as_slice(), &[1]);
        assert_eq!(nv.as_nested_slice(), nr.as_nested_slice());

        assert!(nv.pop());
        assert!(nr.pop());
        assert!(nv.is_empty());
        assert!(nr.is_empty());
        assert_eq!(nv.starts(), &[] as &[usize]); // canonical empty state
        assert!(!nv.pop());
        assert!(!nr.pop());

        // Reusable after emptying.
        nv.push([7]);
        nr.push([7]);
        assert_eq!(&nv[0], &[7]);
        assert_eq!(&nr[0], &[7]);
    }

    // ── Display ───────────────────────────────────────────────────────

    #[test]
    fn display_formats_groups() {
        let nv: NestedVec<u8> = nested![[1, 2], [3]];
        assert_eq!(format!("{nv}"), "[[1, 2], [3]]");
        assert_eq!(nv.to_string(), "[[1, 2], [3]]");
        assert_eq!(format!("{}", nv.as_nested_slice()), format!("{nv:?}"));
    }

    #[test]
    fn subview_compares_and_copies_group_wise() {
        let nv: NestedVec<u8> = nested![[1], [2, 3], [4]];
        let tail: NestedVec<u8> = nested![[2, 3], [4]];

        // Subview starts are offset into `nv`'s buffer, but equality and
        // `to_nested_vec` operate on groups.
        let sub = nv.get(1..3).unwrap();
        assert_eq!(sub, tail.as_nested_slice());

        let copy: NestedVec<u8> = sub.to_nested_vec();
        assert_eq!(copy, tail);
        assert_eq!(copy.as_slice(), &[2, 3, 4]);
        assert_eq!(copy.starts(), &[0, 2, 3]);
    }
}
