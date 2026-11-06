//! Traits for nested arrays
//!
//! A "nested" collection is a flattened storage of elements `T` together with an
//! array of start indices that define sub‑slices. Four traits cover the
//! capability axis: read‑only access ([`Nested`]), in‑place mutation
//! ([`NestedFixedMut`]), growth with an associated error ([`NestedVariableMut`], plus the
//! blanket [`NestedInfallibleMut`] for infallible implementors), and
//! construction from raw parts ([`NestedFrom`]).
//!
//! # Two indexing levels
//!
//! Every API is named for the level it operates on:
//!
//! - **Element level (flat)** uses the standard slice names: [`get`](Nested::get),
//!   [`get_or`](Nested::get_or), [`iter`](Nested::iter), [`len`](Nested::len),
//!   [`is_empty`](Nested::is_empty), [`first`](Nested::first),
//!   [`last`](Nested::last), and the `Index`/`IndexMut` operators on the
//!   concrete types. These all address the flat `values()` buffer.
//! - **Group level (nested)** is always spelled out: [`group`](Nested::group),
//!   [`group_or`](Nested::group_or), [`groups`](Nested::groups),
//!   [`count`](Nested::count) (the number of groups),
//!   [`group_mut`](NestedFixedMut::group_mut), [`groups_mut`](NestedFixedMut::groups_mut).

use crate::{NestedIndex, NestedIter, NestedIterMut, NestedSlice, NestedSliceMut, Offset};
use std::slice::SliceIndex;

/// A trait representing a **nested** (jagged) sequence of values.
///
/// A nested structure is a sequence of *groups*, each group being a contiguous slice
/// of elements of type `T`. Internally, the elements are stored in a flat array
/// (`values`), and each group is defined by its starting index in that array
/// (`starts`). This layout enables efficient storage and indexed access.
///
/// # Naming conventions
///
/// - **Group**: a single contiguous slice of elements (inner array).
/// - **Element**: a single value of type `T` within a group.
///
/// # Implementors
///
/// - [`NestedVec`](crate::NestedVec) – an owned, growable nested vector.
/// - [`NestedArray`](crate::NestedArray) – an owned, fixed-capacity nested array.
/// - [`NestedSlice`](crate::NestedSlice) – a read-only borrowed nested view.
/// - [`NestedSliceMut`](crate::NestedSliceMut) – a mutable borrowed nested view.
pub trait Nested<T, O: Offset = usize> {
    /// Returns the flat array of all element values (concatenated group contents).
    fn values(&self) -> &[T];

    /// Returns the slice of start indices delimiting each group.
    ///
    /// When there is at least one group, this slice has one more entry than the
    /// number of groups: group `i` spans `values()[starts()[i]..starts()[i + 1]]`,
    /// and the final entry equals `values().len()`.
    fn starts(&self) -> &[O];

    // ── element level ─────────────────────────────────────────────────

    /// Returns a reference to an element or element subslice of the flat
    /// `values()` buffer, or `None` if out of bounds.
    #[inline]
    fn get<'a, I: SliceIndex<[T]>>(&'a self, index: I) -> Option<&'a I::Output>
    where
        T: 'a,
    {
        self.values().get(index)
    }

    /// Like [`get`](Self::get), but returns `default` when out of bounds.
    #[inline]
    fn get_or<'a, I: SliceIndex<[T]>>(&'a self, index: I, default: &'a I::Output) -> &'a I::Output
    where
        T: 'a,
    {
        self.get(index).unwrap_or(default)
    }

    /// Iterates over all elements of the flat `values()` buffer.
    #[inline]
    fn iter(&self) -> core::slice::Iter<'_, T> {
        self.values().iter()
    }

    /// Returns the total number of elements (across all groups).
    #[inline]
    fn len(&self) -> usize {
        self.values().len()
    }

    /// Returns `true` if there are no elements.
    #[inline]
    fn is_empty(&self) -> bool {
        self.values().is_empty()
    }

    /// Returns a reference to the first element, or `None` if empty.
    #[inline]
    fn first(&self) -> Option<&T> {
        self.values().first()
    }

    /// Returns a reference to the last element, or `None` if empty.
    #[inline]
    fn last(&self) -> Option<&T> {
        self.values().last()
    }

    // ── group level ───────────────────────────────────────────────────

    /// Returns the number of groups.
    #[inline]
    fn count(&self) -> usize {
        self.starts().len().saturating_sub(1)
    }

    /// Returns a reference to the group specified by `index`, or `None` if
    /// out of bounds. `usize` yields `&[T]`; `(group, element)` yields `&T`.
    #[inline]
    fn group<I: NestedIndex<T, O>>(&self, index: I) -> Option<&I::Output>
    where
        Self: Sized,
    {
        index.get(self)
    }

    /// Like [`group`](Self::group), but returns `default` when out of bounds.
    #[inline]
    fn group_or<'a, I: NestedIndex<T, O>>(
        &'a self,
        index: I,
        default: &'a I::Output,
    ) -> &'a I::Output
    where
        Self: Sized,
    {
        index.get(self).unwrap_or(default)
    }

    /// Creates an iterator over all groups.
    #[inline]
    fn groups(&self) -> NestedIter<'_, T, O> {
        NestedIter::from_parts(self.starts(), self.values(), 0, self.count())
    }

    /// Converts this nested structure into a borrowed [`NestedSlice`].
    #[inline]
    fn borrow(&self) -> NestedSlice<'_, T, O>
    where
        Self: Sized,
    {
        NestedSlice::from_nested(self)
    }
}

/// A trait for **in-place mutation** of a nested sequence.
///
/// Extends [`Nested<T>`] with methods that modify existing elements. It does
/// *not* allow adding or removing elements — that's [`NestedVariableMut`], which
/// borrowed views cannot honestly implement (a `&mut`-slice view can neither
/// grow nor shrink what it borrows).
///
/// # Implementors
///
/// - [`NestedVec`](crate::NestedVec)
/// - [`NestedArray`](crate::NestedArray)
/// - [`NestedSliceMut`](crate::NestedSliceMut)
pub trait NestedFixedMut<T, O: Offset = usize>: Nested<T, O> {
    /// Returns a mutable reference to the flat array of all element values.
    fn values_mut(&mut self) -> &mut [T];

    // ── element level ─────────────────────────────────────────────────

    /// Returns a mutable reference to an element or element subslice of the
    /// flat `values()` buffer, or `None` if out of bounds.
    #[inline]
    fn get_mut<'a, I: SliceIndex<[T]>>(&'a mut self, index: I) -> Option<&'a mut I::Output>
    where
        T: 'a,
    {
        self.values_mut().get_mut(index)
    }

    /// Iterates over all elements of the flat `values()` buffer, mutably.
    #[inline]
    fn iter_mut(&mut self) -> core::slice::IterMut<'_, T> {
        self.values_mut().iter_mut()
    }

    // ── group level ───────────────────────────────────────────────────

    /// Returns a mutable reference to the group specified by `index`, or
    /// `None` if out of bounds.
    #[inline]
    fn group_mut<I: NestedIndex<T, O>>(&mut self, index: I) -> Option<&mut I::Output>
    where
        Self: Sized,
    {
        index.get_mut(self)
    }

    /// Creates an iterator over all groups, yielding mutable slices.
    #[inline]
    fn groups_mut(&mut self) -> NestedIterMut<'_, T, O> {
        self.borrow_mut().into_iter()
    }

    /// Converts this nested structure into a mutable borrowed [`NestedSliceMut`].
    fn borrow_mut(&mut self) -> NestedSliceMut<'_, T, O>;
}

/// A trait for **growing and shrinking** a nested sequence, with an
/// associated error type.
///
/// Infallible implementors ([`NestedVec`](crate::NestedVec)) use
/// `Error = Infallible` and get the panic-free unwrapping methods of
/// [`NestedInfallibleMut`] for free. Fixed-capacity implementors
/// ([`NestedArray`](crate::NestedArray)) use `Error = NestedError`, making
/// overflow visible at the call site instead of a hidden panic.
///
/// | Method             | Meaning                                                              |
/// |--------------------|----------------------------------------------------------------------|
/// | `try_push`         | Add a **new group** consisting of a single element.                  |
/// | `try_push_group`   | Add a **new group** with the given items.                            |
/// | `try_extend`       | Extend the **last group** with one element; creates one if empty.    |
/// | `try_extend_group` | Extend the **last group** with items; creates one if empty.          |
/// | `truncate`         | Keep only the first `len` **elements**.                              |
/// | `pop`              | Remove the last **element**.                                         |
/// | `clear`            | Remove all groups.                                                   |
///
/// Like the read APIs, the unsuffixed methods operate on single values and the
/// explicitly named `_group` variants on whole groups.
///
/// Implementations must keep `values` and `starts` consistent (`starts` is
/// sorted and all indices are within the bounds of `values`).
///
/// # Implementors
///
/// - [`NestedVec`](crate::NestedVec)
/// - [`NestedArray`](crate::NestedArray)
pub trait NestedVariableMut<T, O: Offset = usize>: NestedFixedMut<T, O> {
    /// The error growth can fail with: [`Infallible`](core::convert::Infallible)
    /// for heap-backed storage, [`NestedError`](crate::NestedError) for
    /// fixed-capacity storage.
    type Error;

    /// Appends a **new group** consisting of a single element.
    fn try_push<U: Into<T>>(&mut self, val: U) -> Result<(), Self::Error>;

    /// Appends a **new group** containing the given items.
    fn try_push_group<U: Into<T>>(
        &mut self,
        items: impl IntoIterator<Item = U>,
    ) -> Result<(), Self::Error>;

    /// Extends the **last group** with a single element, creating the group
    /// if the structure is empty.
    fn try_extend<U: Into<T>>(&mut self, val: U) -> Result<(), Self::Error>;

    /// Extends the **last group** with the given items, creating the group if
    /// the structure is empty.
    fn try_extend_group<U: Into<T>>(
        &mut self,
        items: impl IntoIterator<Item = U>,
    ) -> Result<(), Self::Error>;

    /// Ends the current group.
    /// The next value, either by `.extend` or `.push`, will be in a new group.
    fn try_separate(&mut self) -> Result<(), Self::Error>;

    /// Keeps only the first `len` **elements**, removing the rest.
    ///
    /// Group boundaries past the cut are dropped; the group containing the
    /// cut is shortened. Has no effect if `len >= self.len()`; `truncate(0)`
    /// is equivalent to [`clear`](Self::clear).
    fn truncate(&mut self, len: usize);

    /// Removes all groups, leaving the nested structure empty.
    fn clear(&mut self);

    /// Returns the total element capacity of the underlying storage.
    fn capacity(&self) -> usize;

    /// Removes the last **element**. Returns `true` if an element was removed.
    #[inline]
    fn pop(&mut self) -> bool {
        match self.len().checked_sub(1) {
            Some(len) => {
                self.truncate(len);
                true
            }
            None => false,
        }
    }

    /// Builds a nested structure from an iterator of groups.
    fn try_from_groups<U, G, I>(iter: I) -> Result<Self, Self::Error>
    where
        Self: Sized + Default,
        U: Into<T>,
        G: IntoIterator<Item = U>,
        I: IntoIterator<Item = G>,
    {
        let mut nested = Self::default();
        for group in iter {
            nested.try_push_group(group.into_iter().map(Into::into))?;
        }
        Ok(nested)
    }
}

/// Infallible growth ergonomics, implemented blanket-wise for every
/// [`NestedVariableMut`] whose `Error` is [`Infallible`](core::convert::Infallible).
///
/// The unwrapping compiles to nothing (`match` on an uninhabited error), so
/// heap-backed storage keeps its plain `push(..)` API at zero runtime cost.
pub trait NestedInfallibleMut<T, O: Offset = usize>:
    NestedVariableMut<T, O, Error = core::convert::Infallible>
{
    /// Appends a **new group** consisting of a single element.
    #[inline]
    fn push<U: Into<T>>(&mut self, val: U) {
        match self.try_push(val) {
            Ok(()) => (),
            Err(e) => match e {},
        }
    }

    /// Appends a **new group** containing the given items.
    #[inline]
    fn push_group<U: Into<T>>(&mut self, items: impl IntoIterator<Item = U>) {
        match self.try_push_group(items) {
            Ok(()) => (),
            Err(e) => match e {},
        }
    }

    /// Extends the **last group** with a single element, creating the group
    /// if the structure is empty.
    #[inline]
    fn extend<U: Into<T>>(&mut self, val: U) {
        match self.try_extend(val) {
            Ok(()) => (),
            Err(e) => match e {},
        }
    }

    /// Extends the **last group** with the given items, creating the group if
    /// the structure is empty.
    #[inline]
    fn extend_group<U: Into<T>>(&mut self, items: impl IntoIterator<Item = U>) {
        match self.try_extend_group(items) {
            Ok(()) => (),
            Err(e) => match e {},
        }
    }

    /// Ends the current group.
    /// The next value, either by `.extend` or `.push`, will be in a new group.
    fn separate(&mut self) {
        match self.try_separate() {
            Ok(()) => (),
            Err(e) => match e {},
        }
    }
    
    /// Builds a nested structure from an iterator of groups.
    #[inline]
    fn from_groups<U, G, I>(iter: I) -> Self
    where
        Self: Sized + Default,
        U: Into<T>,
        G: IntoIterator<Item = U>,
        I: IntoIterator<Item = G>,
    {
        match Self::try_from_groups(iter) {
            Ok(nested) => nested,
            Err(e) => match e {},
        }
    }
}

impl<T, O: Offset, N: NestedVariableMut<T, O, Error = core::convert::Infallible>>
    NestedInfallibleMut<T, O> for N
{
}

/// A trait for **constructing borrowed views** over existing storage.
///
/// Split off from the read trait so that [`Nested`] carries no constructors
/// (which would force `Self: Sized` and a lifetime that owned types never
/// use).
///
/// # Implementors
///
/// - [`NestedSlice`](crate::NestedSlice)
pub trait NestedFrom<'a, T, O: Offset + 'a = usize>: Nested<T, O> {
    /// Creates a view over the given raw parts.
    ///
    /// The parts must uphold the nested invariant: `starts` is sorted, and is
    /// either empty (together with `values`) or ends with `values.len()`.
    fn from_raw_parts(values: &'a [T], starts: &'a [O]) -> Self;

    /// Creates a view borrowing an existing nested structure.
    #[inline]
    fn from_nested(nested: &'a impl Nested<T, O>) -> Self
    where
        Self: Sized,
        T: 'a,
    {
        Self::from_raw_parts(nested.values(), nested.starts())
    }
}
