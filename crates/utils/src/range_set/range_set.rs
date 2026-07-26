//! A set of non-overlapping ranges, stored as sorted boundaries.

use core::borrow::Borrow;
use core::fmt::Debug;
use core::iter::FusedIterator;
use core::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroIsize, NonZeroU8,
    NonZeroU16, NonZeroU32, NonZeroU64, NonZeroU128, NonZeroUsize,
};
use core::ops::{
    BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign,  Deref, Not, Range,
    RangeBounds, RangeFrom, RangeFull, RangeTo, Sub, SubAssign,
};
use std::collections::Bound;
use std::marker::Destruct;
use std::ops;
use std::slice::try_range;
use smallvec::SmallVec;

use super::merge_state::{
    BoolOpMergeState, Cloned, DiffOp, InPlaceMergeState, IntersectionOp, UnionOp, VecMergeState,
    XorOp, is_even, is_odd,
};

/// Never gallop: intersection and difference results are built in order, so
/// the multi-cursor path would only add comparisons.
const NO_GALLOP: usize = usize::MAX;
/// Stop at the first produced element (used by the predicates).
const STOP_EARLY: usize = 0;

// ---------------------------------------------------------------------------
// RangeSet
// ---------------------------------------------------------------------------

/// A set of non-overlapping ranges of `T`.
///
/// ```
/// # use rangeset2::{RangeSet, RangeSet2};
/// let mut a: RangeSet2<i32> = RangeSet::from(10..);
/// let b: RangeSet2<i32> = RangeSet::from(1..5);
///
/// a |= b;
/// let r = !a;
/// ```
///
/// Internally this is a `SmallVec<T, N>` of sorted range boundaries, so `N`
/// boundaries — that is, `N / 2` bounded ranges — live inline before the set
/// spills to the heap. Start boundaries are inclusive, end boundaries are
/// exclusive, and adjacent ranges are merged.
///
/// Because an unbounded end is just an odd number of boundaries, this can
/// also represent infinite sets, and therefore supports negation and all the
/// other boolean operations.
///
/// # Complexity
///
/// Comparisons, for sets of `N` boundaries:
///
/// | operation    | best      | worst     | remark                   |
/// |--------------|-----------|-----------|--------------------------|
/// | negation     | 1         | O(N)      |                          |
/// | union        | O(log(N)) | O(N)      | binary merge             |
/// | intersection | O(log(N)) | O(N)      | binary merge             |
/// | difference   | O(log(N)) | O(N)      | binary merge             |
/// | xor          | O(log(N)) | O(N)      | binary merge             |
/// | membership   | O(log(N)) | O(log(N)) | binary search            |
/// | is_disjoint  | O(log(N)) | O(N)      | binary merge with cutoff |
/// | is_subset    | O(log(N)) | O(N)      | binary merge with cutoff |
///
/// Copies are more interesting. The in-place operations (`|=`, and every
/// operator with an owned left-hand side) write the result over the left-hand
/// side: if it ends up with the same number of boundaries there are no copies
/// beyond the changed boundaries themselves and no allocation, and only a
/// result larger than the left-hand side's capacity allocates at all.
pub struct RangeSet<T, const N: usize = 2>(SmallVec<T, N>);

/// A range set with two boundaries stored inline — one bounded range, or one
/// unbounded one.
pub type RangeSet2<T> = RangeSet<T, 2>;

impl<T, const N: usize> Default for RangeSet<T, N> {
    fn default() -> Self {
        Self(SmallVec::new())
    }
}

impl<T: Clone, const N: usize> Clone for RangeSet<T, N> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
    fn clone_from(&mut self, source: &Self)
    where
        Self: Destruct,
    {
        self.0.clone_from(&source.0)
    }
}

impl<T, const N: usize> Deref for RangeSet<T, N> {
    type Target = RangeSetRef<T>;

    fn deref(&self) -> &Self::Target {
        RangeSetRef::from_boundaries(&self.0)
    }
}

impl<T, const N: usize> AsRef<RangeSetRef<T>> for RangeSet<T, N> {
    fn as_ref(&self) -> &RangeSetRef<T> {
        self
    }
}

impl<T, const N: usize> Borrow<RangeSetRef<T>> for RangeSet<T, N> {
    fn borrow(&self) -> &RangeSetRef<T> {
        self
    }
}

impl<T: PartialEq, const N: usize, R: AsRef<RangeSetRef<T>>> PartialEq<R> for RangeSet<T, N> {
    fn eq(&self, that: &R) -> bool {
        self.boundaries() == that.as_ref().boundaries()
    }
}

impl<T: Eq, const N: usize> Eq for RangeSet<T, N> {}

impl<T: Debug, const N: usize> Debug for RangeSet<T, N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        Debug::fmt(&**self, f)
    }
}

impl<T, const N: usize> RangeSet<T, N> {
    /// Create a range set from the given boundaries.
    ///
    /// Returns `None` unless the boundaries are strictly sorted.
    pub fn new(boundaries: SmallVec<T, N>) -> Option<Self>
    where
        T: Ord,
    {
        is_strictly_sorted(&boundaries).then(|| Self(boundaries))
    }

    /// Create a range set without checking that the boundaries are strictly
    /// sorted.
    ///
    /// # Safety
    ///
    /// No memory safety invariant is broken by unsorted boundaries, but every
    /// operation on the resulting set may produce nonsense.
    pub unsafe fn new_unchecked(boundaries: SmallVec<T, N>) -> Self {
        Self(boundaries)
    }

    /// Iterate over the ranges in this range set.
    pub fn iter(&self) -> Iter<'_, T> {
        Iter(&self.0)
    }

    /// The boundaries of this range set as a `SmallVec`.
    pub fn into_inner(self) -> SmallVec<T, N> {
        self.0
    }
}

impl<T: Boundary, const N: usize> RangeSet<T, N> {
    /// The empty range set.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The range set containing every value.
    pub fn all() -> Self {
        Self::from_range_from(T::min_value())
    }

    fn from_range(range: Range<T>) -> Self {
        let mut boundaries = SmallVec::new();
        if range.start < range.end {
            boundaries.push(range.start);
            boundaries.push(range.end);
        }
        Self(boundaries)
    }

    fn from_range_from(start: T) -> Self {
        let mut boundaries = SmallVec::new();
        boundaries.push(start);
        Self(boundaries)
    }

    fn from_range_until(end: T) -> Self {
        let mut boundaries = SmallVec::new();
        if !end.is_min_value() {
            boundaries.push(T::min_value());
            boundaries.push(end);
        }
        Self(boundaries)
    }
}

impl<T: Boundary + Clone, const N: usize> RangeSet<T, N> {
    /// Intersection, in place.
    pub fn intersection_with(&mut self, that: &RangeSetRef<T>) {
        self.merge_with(that, IntersectionOp::<NO_GALLOP>);
    }

    /// Union, in place.
    pub fn union_with(&mut self, that: &RangeSetRef<T>) {
        self.merge_with(that, UnionOp);
    }

    /// Difference, in place.
    pub fn difference_with(&mut self, that: &RangeSetRef<T>) {
        self.merge_with(that, DiffOp::<NO_GALLOP>);
    }

    /// Symmetric difference (xor), in place.
    pub fn symmetric_difference_with(&mut self, that: &RangeSetRef<T>) {
        self.merge_with(that, XorOp);
    }

    fn merge_with<O>(&mut self, that: &RangeSetRef<T>, op: O)
    where
        O: for<'a> binary_merge::MergeOperation<InPlaceMergeState<'a, T, Cloned<'a, T>, N>>,
    {
        InPlaceMergeState::merge(&mut self.0, Cloned(that.boundaries()), op);
    }
}

impl<T: Boundary, const N: usize> From<bool> for RangeSet<T, N> {
    fn from(value: bool) -> Self {
        if value { Self::all() } else { Self::empty() }
    }
}

impl<T: Boundary, const N: usize> From<Range<T>> for RangeSet<T, N> {
    fn from(value: Range<T>) -> Self {
        Self::from_range(value)
    }
}

impl<T: Boundary, const N: usize> From<RangeFrom<T>> for RangeSet<T, N> {
    fn from(value: RangeFrom<T>) -> Self {
        Self::from_range_from(value.start)
    }
}

impl<T: Boundary, const N: usize> From<RangeTo<T>> for RangeSet<T, N> {
    fn from(value: RangeTo<T>) -> Self {
        Self::from_range_until(value.end)
    }
}

impl<T: Boundary, const N: usize> From<RangeFull> for RangeSet<T, N> {
    fn from(_: RangeFull) -> Self {
        Self::all()
    }
}

impl<T: Boundary, const N: usize> From<Set<T>> for RangeSet<T, N> {
    fn from(value: Set<T>) -> Self {
        match value {
            (Bound::Included(start), Bound::Excluded(end)) => Self::from_range(start..end),
            (Bound::Excluded(start), Bound::Included(end)) => unreachable!("Excluded start, Included end"),
            (Bound::Unbounded, Bound::Excluded(end)) => Self::from_range_until(end),
            (Bound::Unbounded, Bound::Included(end)) => Self::from_range_until(end),
            (Bound::Included(start), Bound::Unbounded) => Self::from_range_from(start),
            (Bound::Excluded(start), Bound::Unbounded) => Self::from_range_from(start),
            (Bound::Unbounded, Bound::Unbounded) => Self::all(),
            _ => unreachable!("Invalid range set boundary"),
        }
    }
}

impl<T: Boundary, const N: usize> FromIterator<Set<T>> for RangeSet<T, N>
where
    T: Clone,
{
    fn from_iter<I: IntoIterator<Item = Set<T>>>(iter: I) -> Self {
        let mut result = Self::empty();
        for range in iter {
            let range: Self = range.into();
            result |= range;
        }
        result
    }
}

// ---------------------------------------------------------------------------
// RangeSetRef
// ---------------------------------------------------------------------------

/// A borrowed range set: the unsized counterpart of [`RangeSet`].
///
/// All the read-only operations live here, so they work on any range set
/// regardless of its inline capacity.
#[repr(transparent)]
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct RangeSetRef<T>([T]);

impl<T: Debug> Debug for RangeSetRef<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "RangeSet{{")?;
        for (i, range) in self.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{range:?}")?;
        }
        write!(f, "}}")
    }
}

impl<T> Default for &RangeSetRef<T> {
    fn default() -> Self {
        RangeSetRef::from_boundaries(&[])
    }
}

impl<T> AsRef<RangeSetRef<T>> for RangeSetRef<T> {
    fn as_ref(&self) -> &RangeSetRef<T> {
        self
    }
}

impl<T> RangeSetRef<T> {
    /// Wrap a slice of boundaries.
    #[inline]
    const fn from_boundaries(boundaries: &[T]) -> &Self {
        // SAFETY: `RangeSetRef<T>` is `#[repr(transparent)]` over `[T]`, so
        // the two have identical layout and pointer metadata. This is exactly
        // what `ref_cast` would generate, minus four proc-macro dependencies.
        unsafe { &*(boundaries as *const [T] as *const Self) }
    }

    /// The empty range set.
    pub const fn empty() -> &'static Self {
        Self::from_boundaries(&[])
    }

    /// A range set that is off before `value` and on at and after it.
    pub const fn single(value: &T) -> &Self {
        Self::from_boundaries(core::slice::from_ref(value))
    }

    /// Wrap a slice of boundaries, checking that they are strictly sorted.
    pub fn new(boundaries: &[T]) -> Option<&Self>
    where
        T: Ord,
    {
        is_strictly_sorted(boundaries).then(|| Self::from_boundaries(boundaries))
    }

    /// Wrap a slice of boundaries without checking that they are strictly
    /// sorted.
    ///
    /// # Safety
    ///
    /// No memory safety invariant is broken by unsorted boundaries, but every
    /// operation on the result may produce nonsense.
    pub  fn new_unchecked(boundaries: &[T]) -> &Self {
        Self::from_boundaries(boundaries)
    }

    /// The boundaries of this range set, guaranteed to be strictly sorted.
    #[inline]
    pub const fn boundaries(&self) -> &[T] {
        &self.0
    }

    /// True if this range set is empty.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// True if this range set contains every value.
    pub fn is_all(&self) -> bool
    where
        T: Boundary,
    {
        self.0.len() == 1 && self.0[0].is_min_value()
    }

    /// True if `value` is in this range set.
    pub fn contains(&self, value: &T) -> bool
    where
        T: Ord,
    {
        contains(&self.0, value)
    }

    /// Iterate over the ranges in this range set.
    #[inline]
    pub fn iter(&self) -> Iter<'_, T> {
        Iter(&self.0)
    }

    /// Split into the parts below and at-or-above `at`, so that `left` agrees
    /// with `self` for all `x < at` and `right` agrees for all `x >= at`.
    ///
    /// This is not the same as clamping the ranges to either side of `at`,
    /// but it needs only a binary search and no allocation.
    pub fn split(&self, at: T) -> (&Self, &Self)
    where
        T: Ord,
    {
        let (left, right) = split(&self.0, at);
        (Self::from_boundaries(left), Self::from_boundaries(right))
    }

    /// True if this range set shares at least one value with `that`.
    pub fn intersects(&self, that: &Self) -> bool
    where
        T: Ord,
    {
        !self.is_disjoint(that)
    }

    /// True if this range set shares no values with `that`.
    pub fn is_disjoint(&self, that: &Self) -> bool
    where
        T: Ord,
    {
        !BoolOpMergeState::merge(&self.0, &that.0, IntersectionOp::<STOP_EARLY>)
    }

    /// True if every value of this range set is also in `that`.
    ///
    /// A range set is a subset of itself.
    pub fn is_subset(&self, that: &Self) -> bool
    where
        T: Ord,
    {
        !BoolOpMergeState::merge(&self.0, &that.0, DiffOp::<STOP_EARLY>)
    }

    /// True if every value of `that` is also in this range set.
    ///
    /// A range set is a superset of itself.
    pub fn is_superset(&self, that: &Self) -> bool
    where
        T: Ord,
    {
        that.is_subset(self)
    }

    /// Intersection, as a new range set.
    pub fn intersection<const N: usize>(&self, that: &Self) -> RangeSet<T, N>
    where
        T: Ord + Clone,
    {
        RangeSet(VecMergeState::merge(
            &self.0,
            &that.0,
            IntersectionOp::<NO_GALLOP>,
        ))
    }

    /// Union, as a new range set.
    pub fn union<const N: usize>(&self, that: &Self) -> RangeSet<T, N>
    where
        T: Ord + Clone,
    {
        RangeSet(VecMergeState::merge(&self.0, &that.0, UnionOp))
    }

    /// Difference, as a new range set.
    pub fn difference<const N: usize>(&self, that: &Self) -> RangeSet<T, N>
    where
        T: Ord + Clone,
    {
        RangeSet(VecMergeState::merge(&self.0, &that.0, DiffOp::<NO_GALLOP>))
    }

    /// Symmetric difference (xor), as a new range set.
    pub fn symmetric_difference<const N: usize>(&self, that: &Self) -> RangeSet<T, N>
    where
        T: Ord + Clone,
    {
        RangeSet(VecMergeState::merge(&self.0, &that.0, XorOp))
    }
}

impl<'a, T> IntoIterator for &'a RangeSetRef<T> {
    type Item = Set<&'a T>;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a RangeSet<T, N> {
    type Item = Set<&'a T>;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

// ---------------------------------------------------------------------------
// ranges and iteration
// ---------------------------------------------------------------------------

/// A range that can appear in a range set.
///
/// Start boundaries are inclusive and end boundaries exclusive, so only these
/// two of the standard range types can come out of one.
pub type Set<T> = (Bound<T>, Bound<T>);

/// Iterator over the ranges of a range set.
pub struct Iter<'a, T>(&'a [T]);

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = (Bound<&'a T>, Bound<&'a T>);

    fn next(&mut self) -> Option<Self::Item> {
        match self.0 {
            [start, end, rest @ ..] => {
                self.0 = rest;
                Some((Bound::Included(start), Bound::Excluded(end)))
            }
            [start] => {
                self.0 = &[];
                Some((Bound::Included(start), Bound::Unbounded))
            }
            [] => None,
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.0.len().div_ceil(2);
        (len, Some(len))
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {}
impl<T> FusedIterator for Iter<'_, T> {}

// ---------------------------------------------------------------------------
// RangeSetEntry
// ---------------------------------------------------------------------------

/// A type that can be a range set boundary.
///
/// Needs a total order and a minimum value; the minimum is what makes
/// negation representable, since `!(a..)` has to start somewhere.
pub trait Boundary: Ord {
    /// The minimum value of this type.
    fn min_value() -> Self;
    
    /// Whether this is the minimum value.
    ///
    /// Separate from `min_value` so that types with an expensive minimum
    /// don't have to construct one just to compare against it.
    fn is_min_value(&self) -> bool;
}

macro_rules! entry_via_min {
    ($($t:ty),* $(,)?) => {
        $(
            impl Boundary for $t {
                #[inline]
                fn min_value() -> Self {
                    <$t>::MIN
                }
                #[inline]
                fn is_min_value(&self) -> bool {
                    *self == <$t>::MIN
                }
            }
        )*
    };
}

entry_via_min!(u8, u16, u32, u64, u128, usize);
entry_via_min!(i8, i16, i32, i64, i128, isize);
entry_via_min!(char);
entry_via_min!(
    NonZeroU8,
    NonZeroU16,
    NonZeroU32,
    NonZeroU64,
    NonZeroU128,
    NonZeroUsize,
    NonZeroI8,
    NonZeroI16,
    NonZeroI32,
    NonZeroI64,
    NonZeroI128,
    NonZeroIsize,
);

macro_rules! entry_via_empty {
    ($($ty:ty $(where $bound:ident)?),* $(,)?) => {
        $(
            impl<$(T: $bound)?> Boundary for $ty {
                #[inline]
                fn min_value() -> Self {
                    Default::default()
                }
                #[inline]
                fn is_min_value(&self) -> bool {
                    self.is_empty()
                }
            }
        )*
    };
}

entry_via_empty!(String, &str, Vec<T> where Ord, &[T] where Ord);

impl<T: Ord> Boundary for Option<T> {
    #[inline]
    fn min_value() -> Self {
        None
    }
    #[inline]
    fn is_min_value(&self) -> bool {
        self.is_none()
    }
}

// ---------------------------------------------------------------------------
// operators
// ---------------------------------------------------------------------------

/// Generates the four owned/borrowed operator impls for one boolean
/// operation.
///
/// The point is which combinations can avoid an allocation: anything with an
/// owned operand merges into that operand's existing buffer. For commutative
/// operations that includes `&a op b`, which merges into `b`.
macro_rules! binop {
    ($op:ident::$method:ident, $assign:ident::$assign_method:ident, $in_place:ident, $alloc:ident, $commutative:literal) => {
        impl<T: Boundary + Clone, const N: usize> $op<RangeSet<T, N>> for RangeSet<T, N> {
            type Output = RangeSet<T, N>;
            fn $method(mut self, that: RangeSet<T, N>) -> Self::Output {
                $assign::$assign_method(&mut self, that);
                self
            }
        }

        impl<T: Boundary + Clone, const N: usize> $op<&RangeSet<T, N>> for RangeSet<T, N> {
            type Output = RangeSet<T, N>;
            fn $method(mut self, that: &RangeSet<T, N>) -> Self::Output {
                self.$in_place(that);
                self
            }
        }

        impl<T: Boundary + Clone, const N: usize> $op<RangeSet<T, N>> for &RangeSet<T, N> {
            type Output = RangeSet<T, N>;
            fn $method(self, mut that: RangeSet<T, N>) -> Self::Output {
                if $commutative {
                    that.$in_place(self);
                    that
                } else {
                    self.$alloc(&that)
                }
            }
        }

        impl<T: Boundary + Clone, const N: usize> $op<&RangeSet<T, N>> for &RangeSet<T, N> {
            type Output = RangeSet<T, N>;
            fn $method(self, that: &RangeSet<T, N>) -> Self::Output {
                self.$alloc(that)
            }
        }
    };
}

binop!(
    BitAnd::bitand,
    BitAndAssign::bitand_assign,
    intersection_with,
    intersection,
    true
);
binop!(BitOr::bitor, BitOrAssign::bitor_assign, union_with, union, true);
binop!(
    BitXor::bitxor,
    BitXorAssign::bitxor_assign,
    symmetric_difference_with,
    symmetric_difference,
    true
);
binop!(
    Sub::sub,
    SubAssign::sub_assign,
    difference_with,
    difference,
    false
);

/// Generates an assign impl. The right-hand side is owned, so its boundaries
/// are moved rather than cloned.
macro_rules! binop_assign {
    ($assign:ident::$method:ident, $op:expr) => {
        impl<T: Ord, const N: usize> $assign for RangeSet<T, N> {
            fn $method(&mut self, that: Self) {
                InPlaceMergeState::merge(&mut self.0, that.0.into_iter(), $op);
            }
        }
    };
}

binop_assign!(BitAndAssign::bitand_assign, IntersectionOp::<NO_GALLOP>);
binop_assign!(BitOrAssign::bitor_assign, UnionOp);
binop_assign!(BitXorAssign::bitxor_assign, XorOp);
binop_assign!(SubAssign::sub_assign, DiffOp::<NO_GALLOP>);

impl<T: Boundary, const N: usize> Not for RangeSet<T, N> {
    type Output = Self;

    /// Negation is a single boundary insertion or removal at the front.
    fn not(mut self) -> Self {
        match self.0.first() {
            Some(first) if first.is_min_value() => {
                self.0.remove(0);
            }
            _ => self.0.insert(0, T::min_value()),
        }
        self
    }
}

impl<T: Boundary + Clone, const N: usize> Not for &RangeSet<T, N> {
    type Output = RangeSet<T, N>;

    fn not(self) -> Self::Output {
        !self.clone()
    }
}

// ---------------------------------------------------------------------------
// boundary slice helpers
// ---------------------------------------------------------------------------

fn is_strictly_sorted<T: Ord>(boundaries: &[T]) -> bool {
    boundaries.windows(2).all(|w| w[0] < w[1])
}

/// For a strictly sorted slice of boundaries, whether `value` is inside.
///
/// A value is inside when an odd number of boundaries precede or equal it.
fn contains<T: Ord>(boundaries: &[T], value: &T) -> bool {
    match boundaries.binary_search(value) {
        Ok(index) => is_even(index),
        Err(index) => is_odd(index),
    }
}

/// Split a strictly sorted slice of boundaries into `left`, `right` at `at`,
/// so that
///
/// ```text
///   contains(left, x)  == contains(boundaries, x)   for x < at
///   contains(right, x) == contains(boundaries, x)   for x >= at
/// ```
///
/// The returned slices are minimal: `left` holds no boundary at or after the
/// split point, and `right` at most one before it.
fn split<T: Ord>(boundaries: &[T], at: T) -> (&[T], &[T]) {
    let len = boundaries.len();
    match boundaries.binary_search(&at) {
        // Left comes out even, so it can just be cut off.
        Ok(i) | Err(i) if is_even(i) => (&boundaries[..i], &boundaries[i..]),
        // `at` is itself an odd boundary, so it turns the set off at the
        // split point and right does not need it.
        Ok(i) => (&boundaries[..i], &boundaries[i.saturating_add(1).min(len)..]),
        // Right is on at the split point, so it needs the boundary just
        // before it to say so.
        Err(i) => (&boundaries[..i], &boundaries[i.saturating_sub(1)..]),
    }
}