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

mod offset;
pub use offset::*;

pub use index::*;










/////////// ARRAY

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
        assert_eq!(nv.count(), 0);
        assert!(nv.first().is_none());
        assert!(nv.last().is_none());
        assert!(nv.group(0).is_none());
    }

    #[test]
    fn empty_iter_returns_nothing() {
        let nv: NestedVec<u8> = nested![];
        let nr = NestedArray::<u8, 16, 8>::new();
        assert_eq!(nv.groups().count(), 0);
        assert_eq!(nr.groups().count(), 0);
        assert_eq!(nv.iter().count(), 0);
    }

    // ── push + extend (single value) ──────────────────────────────────

    #[test]
    fn push_then_extend_grows_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push(1u8);
        nv.extend(2u8);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push(1u8).unwrap();
        nr.try_extend(2u8).unwrap();

        assert_eq!(nv.count(), nr.count());
        assert_eq!(nv.count(), 1);
        assert_eq!(nv.len(), 2);
        assert_eq!(nv.values(), nr.values());
        assert_eq!(nv.group(0), nr.group(0));
        assert_eq!(nv.group(0), Some(&[1u8, 2] as &[u8]));
    }

    #[test]
    fn extend_on_empty_starts_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.extend(99u8);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_extend(99u8).unwrap();

        assert_eq!(nv.count(), nr.count());
        assert_eq!(nv.count(), 1);
        assert_eq!(nv.group(0), Some(&[99u8] as &[u8]));
        assert_eq!(nr.group(0), Some(&[99u8] as &[u8]));
    }

    // ── push_group / extend_group (multi-value) ───────────────────────

    #[test]
    fn push_group_creates_new_groups() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_group([1u8, 2]);
        nv.push_group([3u8]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([1u8, 2]).unwrap();
        nr.try_push_group([3u8]).unwrap();

        assert_eq!(nv.count(), nr.count());
        assert_eq!(nv.count(), 2);
        assert_eq!(nv.values(), nr.values());
        assert_eq!(nv.group(0), Some(&[1u8, 2] as &[u8]));
        assert_eq!(nv.group(1), Some(&[3u8] as &[u8]));
    }

    #[test]
    fn extend_group_grows_last_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_group([1u8]);
        nv.extend_group([2u8, 3]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([1u8]).unwrap();
        nr.try_extend_group([2u8, 3]).unwrap();

        assert_eq!(nv.count(), nr.count());
        assert_eq!(nv.count(), 1);
        assert_eq!(nv.values(), nr.values());
        assert_eq!(nv.group(0), Some(&[1u8, 2, 3] as &[u8]));
    }

    #[test]
    fn extend_group_on_empty_starts_group() {
        let mut nv: NestedVec<u8> = nested![];
        nv.extend_group([5u8, 6]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_extend_group([5u8, 6]).unwrap();

        assert_eq!(nv.count(), nr.count());
        assert_eq!(nv.count(), 1);
        assert_eq!(nv.group(0), Some(&[5u8, 6] as &[u8]));
    }

    // ── iteration ─────────────────────────────────────────────────────

    #[test]
    fn multiple_groups_iter_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_group([10u8]);
        nv.push_group([20u8, 30]);
        nv.push_group([40u8]);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([10u8]).unwrap();
        nr.try_push_group([20u8, 30]).unwrap();
        nr.try_push_group([40u8]).unwrap();

        let nv_groups: Vec<&[u8]> = nv.groups().collect();
        let nr_groups: Vec<&[u8]> = nr.groups().collect();
        assert_eq!(nv_groups, nr_groups);
        assert_eq!(nv_groups, vec![&[10u8] as &[u8], &[20u8, 30], &[40u8]]);

        // Flat element iteration.
        let flat: Vec<u8> = nv.iter().copied().collect();
        assert_eq!(flat, vec![10, 20, 30, 40]);
    }

    // ── clear + reuse ─────────────────────────────────────────────────

    #[test]
    fn clear_then_reuse() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_group([1u8, 2, 3]);
        nv.clear();
        nv.push_group([4u8]);
        nv.extend(5u8);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([1u8, 2, 3]).unwrap();
        nr.clear();
        nr.try_push_group([4u8]).unwrap();
        nr.try_extend(5u8).unwrap();

        assert_eq!(nv.count(), nr.count());
        assert_eq!(nv.count(), 1);
        assert_eq!(nv.group(0), Some(&[4u8, 5] as &[u8]));
        assert_eq!(nr.group(0), Some(&[4u8, 5] as &[u8]));
    }

    // ── NestedSlice roundtrip ─────────────────────────────────────────

    #[test]
    fn as_nested_slice_roundtrip() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_group([1u8, 2]);
        nv.push_group([3u8]);

        let ns = nv.borrow();
        assert_eq!(ns.count(), 2);
        assert_eq!(ns.group(0), Some(&[1u8, 2] as &[u8]));
        assert_eq!(ns.group(1), Some(&[3u8] as &[u8]));

        let nv2: NestedVec<u8> = NestedVec::from_nested(&ns);
        assert_eq!(nv, nv2);
    }

    #[test]
    fn nested_array_as_slice_roundtrip() {
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([10u8, 20]).unwrap();
        nr.try_push_group([30u8]).unwrap();
        let ps = nr.borrow();
        assert_eq!(ps.count(), 2);
        assert_eq!(ps.group(0), Some(&[10u8, 20] as &[u8]));
        assert_eq!(ps.group(1), Some(&[30u8] as &[u8]));

        let nv: NestedVec<u8> = NestedVec::from_nested(&ps);
        assert_eq!(nv.count(), 2);
        assert_eq!(nv.group(0), Some(&[10u8, 20] as &[u8]));
        assert_eq!(nv.group(1), Some(&[30u8] as &[u8]));
    }

    // ── bounds checking ───────────────────────────────────────────────

    #[test]
    fn group_out_of_bounds_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push(1u8);

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push(1u8).unwrap();

        assert_eq!(nv.count(), nr.count());
        assert!(nv.group(0).is_some());
        assert!(nv.group(1).is_none());
        assert!(nr.group(0).is_some());
        assert!(nr.group(1).is_none());
    }

    // ── element vs group indexing ─────────────────────────────────────

    #[test]
    fn element_index_is_flat() {
        let nv: NestedVec<u8> = nested![[10u8, 20], [30u8]];
        assert_eq!(nv[0], 10);
        assert_eq!(nv[2], 30);
        assert_eq!(&nv[1..3], &[20, 30]);
        assert_eq!(nv.get(1), Some(&20));
        assert_eq!(nv.get(9), None);
        assert_eq!(nv.get_or(9, &7), &7);
    }

    #[test]
    fn tuple_index_addresses_group_element() {
        let mut nv: NestedVec<u8> = nested![[10u8, 20], [30u8]];
        assert_eq!(nv.group((0, 1)), Some(&20));
        assert_eq!(nv.group((1, 0)), Some(&30));
        assert_eq!(nv.group((1, 1)), None);
        assert_eq!(nv.group((2, 0)), None);
        *nv.group_mut((0, 1)).unwrap() = 99;
        assert_eq!(nv.group(0), Some(&[10u8, 99] as &[u8]));
    }

    #[test]
    fn from_values_and_indexing() {
        let nv: NestedVec<u8> = nested![10, 20, 30];
        assert_eq!(nv.count(), 3);
        assert_eq!(nv.group(0), Some(&[10u8] as &[u8]));
        assert_eq!(nv.group(1), Some(&[20u8] as &[u8]));
        assert_eq!(nv.group(2), Some(&[30u8] as &[u8]));
        assert_eq!(nv.values(), &[10, 20, 30]);
    }

    // ── group_mut ─────────────────────────────────────────────────────

    #[test]
    fn group_mut_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        nv.push_group([1u8, 2, 3]);
        nv.group_mut(0).unwrap()[1] = 99;

        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([1u8, 2, 3]).unwrap();
        nr.group_mut(0).unwrap()[1] = 99;

        assert_eq!(nv.group(0), nr.group(0));
        assert_eq!(nv.group(0), Some(&[1u8, 99, 3] as &[u8]));
    }

    // ── first / last (element level) ──────────────────────────────────

    #[test]
    fn first_and_last_consistent() {
        let mut nv: NestedVec<u8> = nested![];
        let mut nr = NestedArray::<u8, 16, 8>::new();

        assert!(nv.first().is_none());
        assert!(nr.first().is_none());

        nv.push_group([1u8]);
        nv.push_group([2u8, 3]);
        nr.try_push_group([1u8]).unwrap();
        nr.try_push_group([2u8, 3]).unwrap();

        assert_eq!(nv.first(), nr.first());
        assert_eq!(nv.last(), nr.last());
        assert_eq!(nv.first(), Some(&1u8));
        assert_eq!(nv.last(), Some(&3u8));
    }

    // ── macro forms ───────────────────────────────────────────────────

    #[test]
    fn nested_macro_group_literals() {
        let nv: NestedVec<u8> = nested![[1, 2], [3, 3], [4, 5]];
        assert_eq!(nv.count(), 3);
        assert_eq!(nv.group(0), Some(&[1u8, 2] as &[u8]));
        assert_eq!(nv.group(1), Some(&[3u8, 3] as &[u8]));
        assert_eq!(nv.group(2), Some(&[4u8, 5] as &[u8]));
    }

    #[test]
    fn nested_macro_flat_literals() {
        let nv: NestedVec<u8> = nested![1, 2, 3];
        assert_eq!(nv.count(), 3);
        assert_eq!(nv.group(1), Some(&[2u8] as &[u8]));
        assert_eq!(nv.values(), &[1, 2, 3]);
    }

    // ── NestedSliceMut ────────────────────────────────────────────────

    #[test]
    fn nested_slice_mut_mutates_in_place() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut view = nv.borrow_mut();
        assert_eq!(view.count(), 2);
        assert_eq!(view.group(0), Some(&[1u8, 2] as &[u8]));
        view.group_mut(0).unwrap()[1] = 99;
        view.group_mut(1).unwrap()[0] = 7;
        assert_eq!(nv.group(0), Some(&[1u8, 99] as &[u8]));
        assert_eq!(nv.group(1), Some(&[7u8] as &[u8]));
    }

    #[test]
    fn nested_slice_mut_consistent_across_owners() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([1u8, 2]).unwrap();
        nr.try_push_group([3u8]).unwrap();

        let mut nv_view = nv.borrow_mut();
        let mut nr_view = nr.borrow_mut();
        assert_eq!(nv_view, nr_view);

        nv_view[2] = 30;
        nr_view[2] = 30;
        assert_eq!(
            nv_view.groups().collect::<Vec<_>>(),
            nr_view.groups().collect::<Vec<_>>()
        );
        assert_eq!(nv.group(1), Some(&[30u8] as &[u8]));
        assert_eq!(nr.group(1), Some(&[30u8] as &[u8]));
    }

    #[test]
    fn nested_slice_mut_roundtrip() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut view = nv.borrow_mut();
        view[2] = 30;
        let copy: NestedVec<u8> = NestedVec::from_nested(&view);
        assert_eq!(copy, nv);
        assert_eq!(copy.group(1), Some(&[30u8] as &[u8]));
    }

    #[test]
    fn nested_slice_mut_empty_default() {
        let mut view: NestedSliceMut<u8> = NestedSliceMut::default();
        assert!(view.is_empty());
        assert_eq!(view.len(), 0);
        assert_eq!(view.count(), 0);
        assert!(view.first().is_none());
        assert!(view.last().is_none());
        assert!(view.group_mut(0).is_none());
    }

    // ── groups_mut / IntoIterator ─────────────────────────────────────

    #[test]
    fn groups_mut_mutates_groups() {
        let mut nv: NestedVec<u8> = nested![[1, 2], [3]];
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([1u8, 2]).unwrap();
        nr.try_push_group([3u8]).unwrap();

        assert_eq!(nv.groups_mut().len(), 2);
        for group in nv.groups_mut() {
            for val in group.iter_mut() {
                *val += 10;
            }
        }
        for group in &mut nr {
            for val in group.iter_mut() {
                *val += 10;
            }
        }

        assert_eq!(nv.values(), &[11, 12, 13]);
        assert_eq!(nv.borrow(), nr.borrow());

        // Through a view, both borrowed and consuming.
        let mut view = nv.borrow_mut();
        for group in &mut view {
            group[0] = 0;
        }
        for group in view {
            group[group.len() - 1] = 9;
        }
        assert_eq!(nv.values(), &[0, 9, 9]);
    }

    #[test]
    fn into_iterator_by_ref() {
        let nv: NestedVec<u8> = nested![[1], [2, 3]];
        let mut groups = Vec::new();
        for group in &nv {
            groups.push(group);
        }
        assert_eq!(groups, vec![&[1u8] as &[u8], &[2u8, 3]]);
        assert_eq!(nv.borrow().into_iter().count(), 2);
        assert_eq!((&nv.borrow()).into_iter().count(), 2);
    }

    // ── truncate / pop (element level) ────────────────────────────────

    #[test]
    fn truncate_and_pop() {
        let mut nv: NestedVec<u8> = nested![[1], [2, 3], [4]];
        let mut nr = NestedArray::<u8, 16, 8>::new();
        nr.try_push_group([1u8]).unwrap();
        nr.try_push_group([2u8, 3]).unwrap();
        nr.try_push_group([4u8]).unwrap();

        nv.truncate(5); // past the end: no-op
        nr.truncate(5);
        assert_eq!(nv.len(), 4);
        assert_eq!(nr.len(), 4);
        assert_eq!(nv.count(), 3);

        // Cut mid-group: the second group is shortened, the third dropped.
        nv.truncate(2);
        nr.truncate(2);
        assert_eq!(nv.len(), 2);
        assert_eq!(nv.count(), 2);
        assert_eq!(nv.values(), &[1, 2]);
        assert_eq!(nv.group(1), Some(&[2u8] as &[u8]));
        assert_eq!(nv.borrow(), nr.borrow());

        assert!(nv.pop());
        assert!(nr.pop());
        assert_eq!(nv.len(), 1);
        assert_eq!(nv.count(), 1);

        assert!(nv.pop());
        assert!(nr.pop());
        assert!(nv.is_empty());
        assert!(nr.is_empty());
        assert_eq!(nv.starts(), &[] as &[usize]); // canonical empty state
        assert!(!nv.pop());
        assert!(!nr.pop());

        // Reusable after emptying.
        nv.push_group([7u8]);
        nr.try_push_group([7u8]).unwrap();
        assert_eq!(nv.group(0), Some(&[7u8] as &[u8]));
        assert_eq!(nr.group(0), Some(&[7u8] as &[u8]));
    }

    // ── Display ───────────────────────────────────────────────────────

    #[test]
    fn display_formats_groups() {
        let nv: NestedVec<u8> = nested![[1, 2], [3]];
        assert_eq!(format!("{nv}"), "[[1, 2], [3]]");
        assert_eq!(nv.to_string(), "[[1, 2], [3]]");
        assert_eq!(format!("{}", nv.borrow()), format!("{nv:?}"));
    }
}
