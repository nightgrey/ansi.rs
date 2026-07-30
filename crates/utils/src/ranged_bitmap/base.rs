//! Base module containing core bitmap operations and utilities.
//!
//! # General
//!
//! ## Performance Characteristics
//!
//! - Individual bit operations: O(1) with single memory access
//! - Range operations: O(n) where n is the number of blocks affected
//! - Full block operations use memset-like optimizations
//! - All functions are const and marked `#[inline(always)]`
//!
//! ## Units
//!
//! Every function here takes **bit** indices and **bit** lengths; the only
//! place `usize` words ("blocks") are counted is [`calculate_capacity`] and
//! the `blocks.len()` bounds checks. Mixing the two up is the one mistake
//! this module is built to make loud, so the debug assertions all compare
//! against `blocks.len() * BITS_IN_USIZE`.
//!
//! ## Safety
//!
//! All functions perform bound checking in debug builds. In release builds,
//! bounds are elided for maximum performance. Callers must ensure valid indices.
//! The shared method bodies every bitmap container gets.
//!
//! The containers here differ only in how they *store* their blocks, so the
//! operations are written once as macros and pasted into each concrete type.
//! Each macro takes the field holding the blocks — an ident (`data`) or a tuple
//! index (`0`) — and expands to inherent methods.
//!
//! # Macros
//! Three quantities, three names, never mixed:
//!
//! | method | unit | meaning |
//! |---|---|---|
//! | `blocks` | `usize` words | how much storage is allocated |
//! | `capacity` | bits | `blocks() * BITS_IN_USIZE`, always derived, never stored |
//! | `len` | bits | how many bits the container logically holds |
//!
//! # The invariant
//!
//! **Every bit at or past `len` is zero.** It costs nothing to maintain (new
//! blocks are allocated zeroed, and only `truncate`/`pop` have to clear a tail)
//! and it is what lets `count_ones`, `iter`, `ranges` and `first_set` read the
//! raw blocks without bounds plumbing. `count_zeros` is then exactly
//! `len - count_ones()`, and every set operation preserves it for free.
//!
//! Fixed-size containers satisfy it trivially: their `len` *is* their capacity.
//!
//! # Indexing
//!
//! Every bit-addressing method takes an `impl BitRange` — a single `usize` or
//! any range shape — so there are no `_range` variants. See
//! [`BitRange`](super::BitIndex) for the resolution table.
//!
//! # The macros
//!
//! - [`bitmap_read`] — everything immutable. Needs `len()` to exist.
//! - [`bitmap_write`] — `unset`, which never changes `len`.
//! - [`bitmap_fixed`] — `set`/`try_set` for containers that cannot grow;
//!   out of range is a bug and panics.
//! - [`bitmap_grow`] — `set` that extends `len`, plus `reserve`, `resize`,
//!   `truncate`, `push`, `pop`.
//! - [`bitmap_ops`] — set operations; [`bitmap_operators`] wires them to
//!   `|`, `&`, `^`, `-` and their assigning forms.
//!
//! A container defines `len()` itself — one line either way — because that is
//! the single thing that genuinely differs between the fixed and growable
//! flavours. `bitmap_fixed!`/`bitmap_grow!` supply the `grow_to_fit`/`clamp_len`
//! hooks that `bitmap_ops!` builds on.
//!
//! This module provides low-level bitmap operations that serve
//! as the foundation for the higher-level `FixedBitMap` interface. All operations
//! are optimized for performance with aggressive inlining and precomputed
//! lookup tables.



use std::ops::Range;
use orengine_utils::hints::{likely, unlikely};
use thiserror::Error;

/// Immutable bitmap operations. See the [module docs](self).
///
/// Expects `len()` and the blocks field to be in scope.
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_read {
    ($blocks:tt) => {
        /// Returns the number of `usize` blocks backing this bitmap.
        #[inline]
        pub fn count(&self) -> usize {
            self.$blocks.len()
        }

        /// Returns the number of bits addressable without reallocating.
        ///
        /// Always `blocks() * usize::BITS`; never stored.
        #[inline]
        pub fn capacity(&self) -> usize {
            $crate::ranged_bitmap::base::calculate_bits(self.$blocks.len())
        }

        /// Returns `true` if the bitmap holds no bits.
        #[inline]
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }

        /// Returns the raw blocks.
        #[inline]
        pub fn as_slice(&self) -> &[usize] {
            &self.$blocks
        }

        /// Gets the value of a single bit.
        ///
        /// Bits at or past [`len`](Self::len) read as `false`. For ranges, use
        /// [`is_set`](Self::is_set).
        #[inline]
        pub fn get(&self, bit: usize) -> bool {
            bit < self.len() && $crate::ranged_bitmap::base::get(&self.$blocks, bit)
        }

        /// Counts the set bits.
        #[inline]
        pub fn count_ones(&self) -> usize {
            $crate::ranged_bitmap::base::count_ones(&self.$blocks)
        }

        /// Counts the clear bits **within [`len`](Self::len)**.
        ///
        /// Padding bits between `len` and `capacity` are not counted, so this
        /// is always `len() - count_ones()`.
        #[inline]
        pub fn count_zeros(&self) -> usize {
            self.len() - self.count_ones()
        }

        /// Iterates every bit, low bit first.
        #[inline]
        pub fn iter(&self) -> $crate::ranged_bitmap::base::Iter<'_> {
            $crate::ranged_bitmap::base::iter(&self.$blocks, self.len())
        }

        /// Iterates the bits selected by `index`.
        ///
        /// The range may run past the end of the bitmap: bits at or past
        /// [`len`](Self::len) are clear by the container invariant, and bits
        /// past the allocation read as `false` too, so nothing is clamped.
        #[inline]
        pub fn iter_range(
            &self,
            index: impl $crate::ranged_bitmap::BitIndex,
        ) -> $crate::ranged_bitmap::base::Iter<'_> {
            let range = index.resolve(self.len());

            $crate::ranged_bitmap::base::Iter::new(&self.$blocks, range.start, range.end)
        }

        /// Iterates the **positions** of set bits, low to high.
        ///
        /// Skips a whole word at a time rather than testing bit by bit, so this
        /// is the cheap way to walk a sparse bitmap.
        #[inline]
        pub fn iter_ones(&self) -> $crate::ranged_bitmap::base::Ones<'_> {
            $crate::ranged_bitmap::base::ones(&self.$blocks, self.len())
        }

        /// Iterates the **positions** of clear bits, low to high.
        #[inline]
        pub fn iter_zeros(&self) -> $crate::ranged_bitmap::base::Zeros<'_> {
            $crate::ranged_bitmap::base::zeros(&self.$blocks, self.len())
        }

        /// Iterates the maximal runs of set bits as half-open ranges.
        #[inline]
        pub fn ranges(&self) -> $crate::ranged_bitmap::base::Ranges<'_> {
            $crate::ranged_bitmap::base::ranges(&self.$blocks, self.len())
        }

        /// Checks whether every bit selected by `index` is set.
        ///
        /// A range extending past [`len`](Self::len) is never all-set (those
        /// bits are clear by the container invariant). An empty range is
        /// vacuously set.
        #[inline]
        pub fn is_set(&self, index: impl $crate::ranged_bitmap::BitIndex) -> bool {
            let range = index.resolve(self.len());

            if range.is_empty() {
                return true;
            }

            if range.end > self.len() {
                return false;
            }

            $crate::ranged_bitmap::base::is_range_set(
                &self.$blocks,
                range.start,
                range.end - range.start,
            )
        }

        /// Checks whether every bit selected by `index` is clear.
        ///
        /// Bits past [`len`](Self::len) count as clear, so a range extending
        /// beyond the end only has to be clear up to `len`.
        #[inline]
        pub fn is_unset(&self, index: impl $crate::ranged_bitmap::BitIndex) -> bool {
            let range = index.resolve(self.len());

            if range.is_empty() || range.start >= self.len() {
                return true;
            }

            let end = range.end.min(self.len());

            $crate::ranged_bitmap::base::is_range_unset(
                &self.$blocks,
                range.start,
                end - range.start,
            )
        }

        /// Finds the first set bit within `index`, or `None` if there is none.
        ///
        /// A plain bounded search: `first_set(10..20)` looks only in that
        /// window, `first_set(10..)` from 10 to the end.
        #[inline]
        pub fn first_set(&self, index: impl $crate::ranged_bitmap::BitIndex) -> Option<usize> {
            let range = index.resolve(self.len());

            $crate::ranged_bitmap::base::first_set(
                &self.$blocks,
                range.start,
                range.end.min(self.len()),
            )
        }

        /// Finds the first clear bit within `index`, or `None` if every bit
        /// there is set.
        ///
        /// A plain bounded search, symmetric with [`first_set`](Self::first_set).
        /// For "the next bit I could allocate", which may lie past the end, use
        /// `next_free`.
        #[inline]
        pub fn first_unset(&self, index: impl $crate::ranged_bitmap::BitIndex) -> Option<usize> {
            let range = index.resolve(self.len());

            $crate::ranged_bitmap::base::first_unset(
                &self.$blocks,
                range.start,
                range.end.min(self.len()),
            )
        }

        /// Returns `true` if no bit is set in both bitmaps.
        pub fn is_disjoint(&self, other: &Self) -> bool {
            let (ours, theirs) = (self.as_slice(), other.as_slice());
            let shared = ours.len().min(theirs.len());

            (0..shared).all(|i| ours[i] & theirs[i] == 0)
        }

        /// Returns `true` if every bit set here is also set in `other`.
        pub fn is_subset(&self, other: &Self) -> bool {
            let (ours, theirs) = (self.as_slice(), other.as_slice());

            ours.iter().enumerate().all(|(i, word)| {
                // Blocks past `other`'s allocation are clear, so any bit we
                // hold out there puts us outside the subset.
                word & !theirs.get(i).copied().unwrap_or(0) == 0
            })
        }

        /// Returns `true` if every bit set in `other` is also set here.
        #[inline]
        pub fn is_superset(&self, other: &Self) -> bool {
            other.is_subset(self)
        }
    };
}

/// Mutating bitmap operations that never change `len`. See the [module docs](self).
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_write_common {
    ($blocks:tt) => {
        /// Returns the raw blocks mutably.
        ///
        /// Writing bits at or past [`len`](Self::len) through this breaks the
        /// container invariant; prefer the checked methods.
        #[inline]
        pub fn as_blocks_mut(&mut self) -> &mut [usize] {
            &mut self.$blocks
        }

        /// Sets the bits selected by `index` to 0.
        ///
        /// The range is clamped to [`len`](Self::len); bits beyond it are
        /// already clear, so this never grows and never errors. `unset(..)`
        /// clears the whole bitmap without changing its length.
        #[inline]
        pub fn unset(&mut self, index: impl $crate::ranged_bitmap::BitIndex) {
            let range = index.resolve(self.len());

            if range.is_empty() || range.start >= self.len() {
                return;
            }

            let end = range.end.min(self.len());

            $crate::ranged_bitmap::base::unset_range(
                &mut self.$blocks,
                range.start,
                end - range.start,
            );
        }
    };
}

/// `set` for containers that cannot grow. See the [module docs](self).
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_write_fixed {
    ($property:tt) => {
        /// Sets the bits selected by `index` to 1.
        ///
        /// # Panics
        ///
        /// If the range extends past [`len`](Self::len). This bitmap has a
        /// fixed size, so that is a caller bug rather than a request to grow;
        /// use [`try_set`](Self::try_set) to handle it.
        #[inline]
        pub fn set(&mut self, index: impl $crate::ranged_bitmap::BitIndex) {
            let range = index.resolve(self.len());

            if range.is_empty() {
                return;
            }

            assert!(
                range.end <= self.len(),
                "bit range {}..{} is out of bounds for a bitmap of {} bits",
                range.start,
                range.end,
                self.len(),
            );

            $crate::ranged_bitmap::base::set_range(
                &mut self.$property,
                range.start,
                range.end - range.start,
            );
        }

        /// Sets the bits selected by `index` to 1, reporting out-of-bounds
        /// instead of panicking.
        #[inline]
        pub fn try_set(
            &mut self,
            index: impl $crate::ranged_bitmap::BitIndex,
        ) -> Result<(), $crate::ranged_bitmap::BitError> {
            let range = index.resolve(self.len());

            if range.is_empty() {
                return Ok(());
            }

            if range.end > self.len() {
                return Err($crate::ranged_bitmap::BitError::OutOfBounds);
            }

            $crate::ranged_bitmap::base::set_range(
                &mut self.$property,
                range.start,
                range.end - range.start,
            );

            Ok(())
        }

        /// Returns the first clear bit, or `None` if the bitmap is full.
        ///
        /// The fixed-size counterpart of the growable `next_free`: there is
        /// nowhere to grow into, so a full bitmap has no free bit.
        #[inline]
        pub fn next_free(&self) -> Option<usize> {
            self.first_unset(..)
        }

        /// No-op growth hook for [`bitmap_ops`]: a fixed bitmap is already as
        /// long as it will ever be, and set operations only ever pair it with
        /// another of the same size.
        ///
        /// Dead when the container opts out of `bitmap_ops!`, as the borrowed
        /// views do — they have no owned result to produce.
        #[inline]
        #[allow(dead_code)]
        fn grow_to_fit(&mut self, _len: usize) {}

        /// No-op shrink hook for [`bitmap_ops`]; see `grow_to_fit`.
        #[inline]
        #[allow(dead_code)]
        fn clamp_len(&mut self, _len: usize) {}
    };
}

/// `set` that grows, plus capacity management. See the [module docs](self).
///
/// Expects `reserve_blocks(&mut self, blocks: usize)` to exist and the `len`
/// field to be named `len`.
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_write_variable {
    ($property:tt) => {
        /// Ensures at least `bits` bits are addressable without reallocating.
        ///
        /// Does not change [`len`](Self::len).
        pub fn reserve(&mut self, bits: usize) {
            self.reserve_blocks($crate::ranged_bitmap::base::calculate_capacity(bits));
        }

        /// Grows or shrinks the bitmap to hold exactly `len` bits.
        ///
        /// Growing adds clear bits; shrinking discards the bits above `len` and
        /// clears them, which is what keeps the container invariant intact.
        pub fn resize(&mut self, len: usize) {
            if len > self.len {
                self.reserve(len);
                self.len = len;
            } else {
                self.truncate(len);
            }
        }

        /// Shortens the bitmap to `len` bits, clearing everything above it.
        ///
        /// Has no effect if `len` is at or past the current length. Capacity is
        /// left alone.
        pub fn truncate(&mut self, len: usize) {
            if len >= self.len {
                return;
            }

            // Restore the invariant: every bit at or past `len` reads zero.
            $crate::ranged_bitmap::base::unset_range(&mut self.$property, len, self.len - len);

            self.len = len;
        }

        /// Sets the bits selected by `index` to 1, growing if they run past the
        /// end.
        ///
        /// `set(..)` fills the bitmap without changing its length, since `..`
        /// resolves against the current length.
        #[inline]
        pub fn set(&mut self, index: impl $crate::ranged_bitmap::BitIndex) {
            let range = index.resolve(self.len);

            if range.is_empty() {
                return;
            }

            self.grow_to_fit(range.end);

            $crate::ranged_bitmap::base::set_range(
                &mut self.$property,
                range.start,
                range.end - range.start,
            );
        }

        /// Returns the first bit available to allocate.
        ///
        /// The first clear bit if there is one, otherwise the first bit past
        /// the end — which setting will grow into. Always succeeds, because a
        /// growable bitmap always has room.
        #[inline]
        pub fn next_free(&self) -> usize {
            self.first_unset(..).unwrap_or(self.len)
        }

        /// Appends a bit to the end of the bitmap.
        #[inline]
        pub fn push(&mut self, value: bool) {
            let bit = self.len;

            self.grow_to_fit(bit + 1);

            if value {
                $crate::ranged_bitmap::base::set(&mut self.$property, bit);
            }
        }

        /// Removes and returns the last bit, or `None` if the bitmap is empty.
        #[inline]
        pub fn pop(&mut self) -> Option<bool> {
            if self.len == 0 {
                return None;
            }

            let bit = self.len - 1;
            let value = $crate::ranged_bitmap::base::get(&self.$property, bit);

            // Clear as we shrink, so the invariant holds for the next `push`.
            $crate::ranged_bitmap::base::unset(&mut self.$property, bit);
            self.len = bit;

            Some(value)
        }

        /// Extends to `len` bits if it is longer than the current length.
        #[inline]
        fn grow_to_fit(&mut self, len: usize) {
            if len > self.len {
                self.reserve(len);
                self.len = len;
            }
        }

        /// Shortens to `len` bits if it is shorter than the current length.
        ///
        /// Unlike `truncate` this does *not* clear the discarded tail: the only
        /// caller is `intersect_with`, which has already masked it to zero.
        #[inline]
        fn clamp_len(&mut self, len: usize) {
            self.len = self.len.min(len);
        }
    };
}

/// Set operations as methods or traits. See the [module docs](self).
///
/// ```
/// bitmap_ops!(impl BitmapVec); // traits
/// bitmap_ops!(const impl BitmapVec); // const traits
/// bitmap_ops!(data); // methods
/// ```
///
/// Wire the [`bitmap_ops`] methods to `|`, `&`, `^`, `-` and their assigning
/// forms, for owned and borrowed operands alike.
///
/// Pass `const` as a second argument for containers generic over `const N`.
#[macro_export]
#[doc(hidden)]
///
/// # Result lengths
///
/// Each result is the tightest length that can hold a set bit, so no operation
/// leaves guaranteed-zero padding (which would inflate `len`, `count_zeros`
/// and equality):
///
/// | op | result length |
/// |---|---|
/// | union (`\|`) | `max(a, b)` |
/// | symmetric difference (`^`) | `max(a, b)` |
/// | intersection (`&`) | `min(a, b)` |
/// | difference (`-`) | `a` |
///
/// The container invariant makes these correct without masking: past the
/// shorter operand's length every bit is already zero, so `&` and `-` cannot
/// produce a set bit out there in the first place.
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_ops {
    // Implement operations as methods.
    ($property:tt) => {
        /// Sets every bit that is set in `other`, growing to fit it.
        pub fn union_with(&mut self, other: &Self) {
            self.grow_to_fit(other.len());

            for (ours, theirs) in self.$property.iter_mut().zip(other.as_slice()) {
                *ours |= *theirs;
            }
        }

        /// Clears every bit that is not also set in `other`.
        ///
        /// Shortens to `other`'s length when that is shorter: nothing past it
        /// can survive the intersection.
        pub fn intersect_with(&mut self, other: &Self) {
            let theirs = other.as_slice();

            for (i, ours) in self.$property.iter_mut().enumerate() {
                // Blocks past `other`'s allocation are clear, so they mask to
                // zero — which is also what clears our discarded tail.
                *ours &= theirs.get(i).copied().unwrap_or(0);
            }

            self.clamp_len(other.len());
        }

        /// Clears every bit that is set in `other`. Length is unchanged.
        pub fn difference_with(&mut self, other: &Self) {
            for (ours, theirs) in self.$property.iter_mut().zip(other.as_slice()) {
                *ours &= !*theirs;
            }
        }

        /// Flips every bit that is set in `other`, growing to fit it.
        pub fn symmetric_difference_with(&mut self, other: &Self) {
            self.grow_to_fit(other.len());

            for (ours, theirs) in self.$property.iter_mut().zip(other.as_slice()) {
                *ours ^= *theirs;
            }
        }

        /// The bits set in either bitmap. Length is `max`.
        pub fn union(&self, other: &Self) -> Self {
            let mut result = self.clone();

            result.union_with(other);

            result
        }

        /// The bits set in both bitmaps. Length is `min`.
        pub fn intersection(&self, other: &Self) -> Self {
            let mut result = self.clone();

            result.intersect_with(other);

            result
        }

        /// The bits set here but not in `other`. Length is this bitmap's.
        pub fn difference(&self, other: &Self) -> Self {
            let mut result = self.clone();

            result.difference_with(other);

            result
        }

        /// The bits set in exactly one of the two. Length is `max`.
        pub fn symmetric_difference(&self, other: &Self) -> Self {
            let mut result = self.clone();

            result.symmetric_difference_with(other);

            result
        }
    };
    // Implement boolean operations as traits.
    (impl $ty:ty) => {
        $crate::bitmap_ops!(@impls [] $ty);
    };
    (const impl $ty:ty) => {
        $crate::bitmap_ops!(@impls [const N: usize,] $ty);
    };

    (@impls [$($generics:tt)*] $ty:ty) => {
        $crate::bitmap_ops!(@op [$($generics)*] $ty, BitOr, bitor, union);
        $crate::bitmap_ops!(@op [$($generics)*] $ty, BitAnd, bitand, intersection);
        $crate::bitmap_ops!(@op [$($generics)*] $ty, BitXor, bitxor, symmetric_difference);
        $crate::bitmap_ops!(@op [$($generics)*] $ty, Sub, sub, difference);

        $crate::bitmap_ops!(@assign [$($generics)*] $ty, BitOrAssign, bitor_assign, union_with);
        $crate::bitmap_ops!(@assign [$($generics)*] $ty, BitAndAssign, bitand_assign, intersect_with);
        $crate::bitmap_ops!(@assign [$($generics)*] $ty, BitXorAssign, bitxor_assign, symmetric_difference_with);
        $crate::bitmap_ops!(@assign [$($generics)*] $ty, SubAssign, sub_assign, difference_with);
    };
    // `$trait` is an ident, not a path: a `path` fragment cannot be followed by
    // `<`, so the `core::ops::` prefix is spelled out here instead.
    (@op [$($generics:tt)*] $ty:ty, $trait:ident, $method:ident, $op:ident) => {
        impl<$($generics)*> core::ops::$trait for $ty {
            type Output = $ty;

            #[inline]
            fn $method(self, rhs: Self) -> Self::Output {
                self.$op(&rhs)
            }
        }

        impl<'a, 'b, $($generics)*> core::ops::$trait<&'b $ty> for &'a $ty {
            type Output = $ty;

            #[inline]
            fn $method(self, rhs: &'b $ty) -> Self::Output {
                self.$op(rhs)
            }
        }
    };
    (@assign [$($generics:tt)*] $ty:ty, $trait:ident, $method:ident, $op:ident) => {
        impl<$($generics)*> core::ops::$trait for $ty {
            #[inline]
            fn $method(&mut self, rhs: Self) {
                self.$op(&rhs);
            }
        }

        impl<'a, $($generics)*> core::ops::$trait<&'a $ty> for $ty {
            #[inline]
            fn $method(&mut self, rhs: &'a $ty) {
                self.$op(rhs);
            }
        }
    };

}


/// Number of bits in a usize
pub const BITS_IN_USIZE: usize = usize::BITS as usize;

#[derive(Debug, Error, PartialEq, Eq, Clone, Copy)]
pub enum BitError {
    /// The requested bit (or range) lies outside the blocks that were provided.
    #[error("bit index out of bounds")]
    OutOfBounds,
}

/// Calculate the number of blocks needed to store a given number of bits.
///
/// This function computes the minimum number of `usize` blocks required to
/// store the specified number of bits, rounding up when necessary. This is
/// a constant function that can be evaluated at compile time.
///
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::calculate_capacity;
///
/// const BLOCKS_64: usize = calculate_capacity(64);
/// const BLOCKS_65: usize = calculate_capacity(65);
///
/// assert_eq!(calculate_capacity(0), 0);  // No bits, no blocks
/// assert_eq!(BLOCKS_64, 1);  // Exactly one block
/// assert_eq!(BLOCKS_65, 2);  // Needs two blocks
/// ```
#[inline(always)]
pub const fn calculate_capacity(requested: usize) -> usize {
    requested.div_ceil(BITS_IN_USIZE)
}

/// Calculate the number of bits that can be stored in a given number of blocks.
///
/// The inverse of [`calculate_capacity`], and the one definition of a
/// container's bit capacity.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::calculate_bits;
///
/// assert_eq!(calculate_bits(0), 0);
/// assert_eq!(calculate_bits(2), 2 * usize::BITS as usize);
/// ```
#[inline(always)]
pub const fn calculate_bits(blocks: usize) -> usize {
    blocks * BITS_IN_USIZE
}

/// Calculate the block index and slot position for a given bit.
///
/// This function converts a global bit index into the corresponding block
/// index and the position within that block.
#[inline(always)]
pub const fn block_and_slot(bit: usize) -> (usize, usize) {
    (block(bit), slot(bit))
}

/// Calculate the block index for a given bit.
///
/// This function converts a global bit index into the corresponding block
/// index.
#[inline(always)]

pub const fn block(bit: usize) -> usize {
    bit / BITS_IN_USIZE
}
/// Calculate the slot index for a given bit.
///
/// This function converts a global bit index into the corresponding slot
/// index.
#[inline(always)]
pub const fn slot(bit: usize) -> usize {
    bit % BITS_IN_USIZE
}

/// Set a single bit to true.
///
/// # Panics
///
/// In debug builds, panics if `bit` is out of bounds. In release builds, bound
/// checking is omitted for performance.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::set;
///
/// let mut blocks = [0usize; 2];
///
/// set(&mut blocks, 10);
/// set(&mut blocks, 70);
///
/// assert!(blocks[0] & (1 << 10) != 0);  // Bit 10 is set
/// assert!(blocks[1] & (1 << 6) != 0);   // Bit 70 is set (block 1, slot 6)
/// ```
#[inline(always)]
pub const fn set(blocks: &mut [usize], bit: usize) {
    debug_assert!(bit < blocks.len() * BITS_IN_USIZE, "`bit` is out of bounds");

    let (block, slot) = block_and_slot(bit);

    blocks[block] |= 1 << slot;
}

/// Set a single bit to true, reporting out-of-bounds instead of panicking.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{try_set, BitError};
///
/// let mut blocks = [0usize; 1];
///
/// assert!(try_set(&mut blocks, 10).is_ok());
/// assert_eq!(try_set(&mut blocks, 64), Err(BitError::OutOfBounds));
///
/// assert!(blocks[0] & (1 << 10) != 0);
/// ```
#[inline(always)]
pub const fn try_set(blocks: &mut [usize], bit: usize) -> Result<(), BitError> {
    if bit >= blocks.len() * BITS_IN_USIZE {
        return Err(BitError::OutOfBounds);
    }

    let (block, slot) = block_and_slot(bit);

    blocks[block] |= 1 << slot;

    Ok(())
}

/// Set a single bit to false.
///
/// # Panics
///
/// In debug builds, panics if `bit` is out of bounds. In release builds, bound
/// checking is omitted for performance.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::unset;
///
/// let mut blocks = [usize::MAX; 1];
///
/// unset(&mut blocks, 10);
///
/// assert!(blocks[0] & (1 << 10) == 0);  // Bit 10 is cleared
/// assert!(blocks[0] & (1 << 11) != 0);  // Other bits remain set
/// ```
#[inline(always)]
pub const fn unset(blocks: &mut [usize], bit: usize) {
    debug_assert!(bit < blocks.len() * BITS_IN_USIZE, "`bit` is out of bounds");

    let (block, slot) = block_and_slot(bit);

    blocks[block] &= !(1 << slot);
}


/// Set a single bit to false, reporting out-of-bounds instead of panicking.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{try_unset, BitError};
///
/// let mut blocks = [usize::MAX; 1];
///
/// assert!(try_unset(&mut blocks, 10).is_ok());
/// assert_eq!(try_unset(&mut blocks, 64), Err(BitError::OutOfBounds));
///
/// assert!(blocks[0] & (1 << 10) == 0);
/// ```
#[inline(always)]
pub const fn try_unset(blocks: &mut [usize], bit: usize) -> Result<(), BitError> {
    if bit >= blocks.len() * BITS_IN_USIZE {
        return Err(BitError::OutOfBounds);
    }

    let (block, slot) = block_and_slot(bit);

    blocks[block] &= !(1 << slot);

    Ok(())
}

/// Get the value of a single bit.
///
/// # Panics
///
/// In debug builds, panics if `bit` is out of bounds. In release builds, bound
/// checking is omitted for performance.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set, get};
///
/// let mut blocks = [0usize; 1];
///
/// set(&mut blocks, 10);
///
/// assert!(get(&blocks, 10));   // Bit 10 is set
/// assert!(!get(&blocks, 11));  // Bit 11 is not set
/// ```
#[inline(always)]
pub const fn get(blocks: &[usize], bit: usize) -> bool {
    debug_assert!(bit < blocks.len() * BITS_IN_USIZE, "`bit` is out of bounds");

    let (block, slot) = block_and_slot(bit);

    blocks[block] & (1 << slot) != 0
}

/// Get the value of a single bit, reporting out-of-bounds instead of panicking.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set, try_get, BitError};
///
/// let mut blocks = [0usize; 1];
///
/// set(&mut blocks, 10);
///
/// assert_eq!(try_get(&blocks, 10), Ok(true));
/// assert_eq!(try_get(&blocks, 11), Ok(false));
/// assert_eq!(try_get(&blocks, 64), Err(BitError::OutOfBounds));
/// ```
#[inline(always)]
pub const fn try_get(blocks: &[usize], bit: usize) -> Result<bool, BitError> {
    if bit >= blocks.len() * BITS_IN_USIZE {
        return Err(BitError::OutOfBounds);
    }

    let (block, slot) = block_and_slot(bit);

    Ok(blocks[block] & (1 << slot) != 0)
}


/// Count the number of set bits (ones) across every block.
///
/// This function iterates over all blocks and uses the hardware-accelerated
/// `count_ones()` method to count set bits efficiently. The operation is
/// O(n) where n is the number of blocks.
///
/// Note this counts the *physical* blocks. Containers that track a logical bit
/// length rely on the invariant that every bit at or past that length is zero,
/// which makes this exact for them too.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set, count_ones};
///
/// let mut blocks = [0usize; 2];
///
/// set(&mut blocks, 10);
/// set(&mut blocks, 70);
/// set(&mut blocks, 127);
///
/// assert_eq!(count_ones(&blocks), 3);
/// ```
pub const fn count_ones(blocks: &[usize]) -> usize {
    let mut count = 0;
    let mut i = 0;

    while i < blocks.len() {
        count += blocks[i].count_ones() as usize;

        i += 1;
    }

    count
}

/// Count the number of clear bits (zeros) across every block.
///
/// This counts zeros in the *physical* blocks, so a container with a logical
/// bit length wants `len - count_ones(..)` instead — see [`count_ones`].
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::count_zeros;
///
/// let blocks = [usize::MAX; 1];  // All bits set
/// assert_eq!(count_zeros(&blocks), 0); // No clear bits
///
/// let blocks = [0usize; 1];      // All bits clear
/// assert_eq!(count_zeros(&blocks), usize::BITS as usize);
/// ```
pub const fn count_zeros(blocks: &[usize]) -> usize {
    let mut count = 0;
    let mut i = 0;

    while i < blocks.len() {
        count += blocks[i].count_zeros() as usize;

        i += 1;
    }

    count
}

/// Iterator over individual bit values, yielded low bit first.
///
/// `pos` and `end` are **bit** positions, never block counts. Positions past
/// the blocks actually provided yield `false` rather than panicking, so a
/// caller may iterate beyond the physical capacity — which is what makes
/// `iter_range` past the end of a bitmap well defined.
pub struct Iter<'a> {
    inner: &'a [usize],
    pos: usize,
    end: usize,
}

impl<'a> Iter<'a> {
    /// Iterate bits `start..end` (bit positions) of `blocks`.
    #[inline]
    pub const fn new(blocks: &'a [usize], start: usize, end: usize) -> Self {
        Iter { inner: blocks, pos: start, end }
    }

    /// Read one bit, treating everything past the physical blocks as clear.
    #[inline]
    const fn bit(&self, pos: usize) -> bool {
        pos < self.inner.len() * BITS_IN_USIZE && get(self.inner, pos)
    }
}

impl Iterator for Iter<'_> {
    type Item = bool;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.end {
            return None;
        }

        let next = self.bit(self.pos);
        self.pos += 1;

        Some(next)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.end - self.pos;

        (remaining, Some(remaining))
    }
}

impl DoubleEndedIterator for Iter<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.pos >= self.end {
            return None;
        }

        self.end -= 1;

        Some(self.bit(self.end))
    }
}

impl ExactSizeIterator for Iter<'_> {}

/// Iterator over maximal runs of set bits, yielded as half-open ranges.
///
/// `pos` and `end` are **bit** positions, never block counts.
pub struct Ranges<'a> {
    inner: &'a [usize],
    pos: usize,
    end: usize,
}

impl<'a> Ranges<'a> {
    /// Iterate the set runs within bits `start..end` (bit positions).
    #[inline]
    pub const fn new(blocks: &'a [usize], start: usize, end: usize) -> Self {
        Ranges { inner: blocks, pos: start, end }
    }

    #[inline]
    const fn bit(&self, pos: usize) -> bool {
        pos < self.inner.len() * BITS_IN_USIZE && get(self.inner, pos)
    }
}

impl Iterator for Ranges<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Self::Item> {
        // Skip to the next set bit
        while self.pos < self.end && !self.bit(self.pos) {
            self.pos += 1;
        }
        if self.pos >= self.end {
            return None;
        }
        let range_start = self.pos;

        // Advance while bits are set
        while self.pos < self.end && self.bit(self.pos) {
            self.pos += 1;
        }
        let range_end = self.pos; // exclusive

        Some(range_start..range_end)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // At least 0, at most every other bit being set (worst case alternating)
        (0, Some((self.end - self.pos).div_ceil(2)))
    }
}

/// Iterator over the **positions** of set bits, low to high.
///
/// Unlike [`Iter`] this skips a whole `usize` at a time via `trailing_zeros`
/// rather than testing bit by bit, which is the reason to reach for a bitmap
/// over a `Vec<bool>` when the data is sparse.
pub struct Ones<'a> {
    blocks: &'a [usize],
    /// Remaining set bits of `blocks[block_idx]`, consumed lowest first.
    current: usize,
    block_idx: usize,
    end: usize,
}

impl<'a> Ones<'a> {
    /// Iterate the positions of set bits within `0..end`.
    #[inline]
    pub fn new(blocks: &'a [usize], end: usize) -> Self {
        Ones {
            current: blocks.first().copied().unwrap_or(0),
            blocks,
            block_idx: 0,
            end,
        }
    }
}

impl Iterator for Ones<'_> {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.current != 0 {
                let bit = self.block_idx * BITS_IN_USIZE + self.current.trailing_zeros() as usize;

                // Clear the lowest set bit.
                self.current &= self.current - 1;

                // Positions ascend, so the first one past `end` ends the walk.
                return if bit < self.end { Some(bit) } else { None };
            }

            self.block_idx += 1;

            if self.block_idx >= self.blocks.len()
                || self.block_idx * BITS_IN_USIZE >= self.end
            {
                return None;
            }

            self.current = self.blocks[self.block_idx];
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.end.saturating_sub(self.block_idx * BITS_IN_USIZE)))
    }
}

/// Iterator over the **positions** of clear bits, low to high.
///
/// The mirror of [`Ones`]; see its docs.
pub struct Zeros<'a> {
    blocks: &'a [usize],
    /// Remaining clear bits of `blocks[block_idx]`, inverted so the same
    /// lowest-set-bit trick applies.
    current: usize,
    block_idx: usize,
    end: usize,
}

impl<'a> Zeros<'a> {
    /// Iterate the positions of clear bits within `0..end`.
    #[inline]
    pub fn new(blocks: &'a [usize], end: usize) -> Self {
        Zeros {
            current: !blocks.first().copied().unwrap_or(0),
            blocks,
            block_idx: 0,
            end,
        }
    }
}

impl Iterator for Zeros<'_> {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.current != 0 {
                let bit = self.block_idx * BITS_IN_USIZE + self.current.trailing_zeros() as usize;

                self.current &= self.current - 1;

                return if bit < self.end { Some(bit) } else { None };
            }

            self.block_idx += 1;

            if self.block_idx * BITS_IN_USIZE >= self.end {
                return None;
            }

            // Past the allocation every bit is clear, so treat missing blocks
            // as zero words — their inverse is all ones.
            self.current = !self.blocks.get(self.block_idx).copied().unwrap_or(0);
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.end.saturating_sub(self.block_idx * BITS_IN_USIZE)))
    }
}

/// Create an iterator over the positions of set bits within `0..len`.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set, ones};
///
/// let mut blocks = [0usize; 2];
///
/// set(&mut blocks, 3);
/// set(&mut blocks, 70);
///
/// assert_eq!(ones(&blocks, 128).collect::<Vec<_>>(), vec![3, 70]);
/// ```
#[inline]
pub fn ones(blocks: &[usize], len: usize) -> Ones<'_> {
    Ones::new(blocks, len)
}

/// Create an iterator over the positions of clear bits within `0..len`.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set_range, unset, zeros};
///
/// let mut blocks = [0usize; 1];
///
/// set_range(&mut blocks, 0, 5);
/// unset(&mut blocks, 2);
///
/// assert_eq!(zeros(&blocks, 5).collect::<Vec<_>>(), vec![2]);
/// ```
#[inline]
pub fn zeros(blocks: &[usize], len: usize) -> Zeros<'_> {
    Zeros::new(blocks, len)
}

/// Create an iterator over bits `0..len`.
///
/// `len` is a **bit** count, not a block count.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set, iter};
///
/// let mut blocks = [0usize; 1];
///
/// set(&mut blocks, 1);
/// set(&mut blocks, 3);
///
/// let bits: Vec<bool> = iter(&blocks, 4).collect();
/// assert_eq!(bits, vec![false, true, false, true]);
/// ```
#[inline]
pub const fn iter(blocks: &[usize], len: usize) -> Iter<'_> {
    Iter::new(blocks, 0, len)
}

/// Create an iterator over the `len` bits starting at `start`.
///
/// Both arguments are **bit** quantities. Bits past the physical capacity of
/// `blocks` read as `false`.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set, iter_range};
///
/// let mut blocks = [0usize; 1];
///
/// set(&mut blocks, 10);
/// set(&mut blocks, 12);
///
/// let bits: Vec<bool> = iter_range(&blocks, 9, 4).collect();
/// assert_eq!(bits, vec![false, true, false, true]);
/// ```
#[inline]
pub const fn iter_range(blocks: &[usize], start: usize, len: usize) -> Iter<'_> {
    Iter::new(blocks, start, start + len)
}

/// Create an iterator over the runs of set bits within bits `0..len`.
///
/// `len` is a **bit** count, not a block count — passing `blocks.len()` here
/// scans only the first few bits and is the bug this signature exists to
/// prevent.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set_range, ranges};
///
/// let mut blocks = [0usize; 2];
///
/// set_range(&mut blocks, 3, 4);
/// set_range(&mut blocks, 70, 2);
///
/// let runs: Vec<_> = ranges(&blocks, 128).collect();
/// assert_eq!(runs, vec![3..7, 70..72]);
/// ```
#[inline]
pub const fn ranges(blocks: &[usize], len: usize) -> Ranges<'_> {
    Ranges::new(blocks, 0, len)
}

/// Get a reference to an array element by index.
///
/// This function provides optimized array access. In test builds, it uses
/// normal indexing for safety. In release builds, it uses unsafe pointer
/// arithmetic for maximum performance while maintaining correctness.
///
/// # Safety
///
/// In release builds, this function performs unchecked access. Callers must
/// ensure the index is within bounds.
const fn get_ref<T>(arr: &[T], idx: usize) -> &T {
    if cfg!(test) {
        &arr[idx]
    } else {
        unsafe { &*arr.as_ptr().add(idx) }
    }
}

/// Get a mutable reference to an array element by index.
///
/// This function provides optimized mutable array access. In test builds,
/// it uses normal indexing for safety. In release builds, it uses unsafe
/// pointer arithmetic for maximum performance while maintaining correctness.
///
/// # Safety
///
/// In release builds, this function performs unchecked access. Callers must
/// ensure the index is within bounds.
const fn get_mut<T>(arr: &mut [T], idx: usize) -> &mut T {
    if cfg!(test) {
        &mut arr[idx]
    } else {
        unsafe { &mut *arr.as_mut_ptr().add(idx) }
    }
}

/// Update a range of bits using optimized block operations.
///
/// The function uses precomputed lookup tables for optimal performance and
/// can perform both set and clear operations based on the `is_set_operation` flag.
const fn update_range(
    blocks: &mut [usize],
    start: usize,
    len: usize,
    set_bits_for_len: &[usize; BITS_IN_USIZE + 1],
    is_set_operation: bool,
) {
    // An empty range touches nothing — bail before the block index below is
    // computed, since `start` may legitimately sit one past the last block.
    if len == 0 {
        return;
    }

    // Three cases are possible:
    // 1. We need to update only one block;
    // 2. We need to update only two blocks;
    // 3. We need to update more than two blocks.
    // It looks obvious, like why did I write this?
    // Because each of these cases has its own algorithm.

    let (block, start_bit) = block_and_slot(start);
    let end = start_bit + len;

    if end <= BITS_IN_USIZE {
        // one block
        let mask = *get_ref(set_bits_for_len, len) << start_bit;

        if is_set_operation {
            *get_mut(blocks, block) |= mask;
        } else {
            *get_mut(blocks, block) &= !mask;
        }
    } else if end <= BITS_IN_USIZE * 2 {
        // two blocks
        let first_block_len = BITS_IN_USIZE - start_bit;
        let second_block_len = len - first_block_len;
        let first_mask = *get_ref(set_bits_for_len, first_block_len) << start_bit;
        let second_mask = *get_ref(set_bits_for_len, second_block_len);

        if is_set_operation {
            *get_mut(blocks, block) |= first_mask;
            *get_mut(blocks, block + 1) |= second_mask;
        } else {
            *get_mut(blocks, block) &= !first_mask;
            *get_mut(blocks, block + 1) &= !second_mask;
        }
    } else {
        // many blocks
        let first_block_len = BITS_IN_USIZE - start_bit;
        let remaining = len - first_block_len;
        let number_of_full_blocks = remaining / BITS_IN_USIZE;
        let last_block_len = remaining % BITS_IN_USIZE;
        let first_mask = *get_ref(set_bits_for_len, first_block_len) << start_bit;

        if is_set_operation {
            *get_mut(blocks, block) |= first_mask;

            if last_block_len > 0 {
                let second_mask = *get_ref(set_bits_for_len, last_block_len);

                *get_mut(blocks, block + number_of_full_blocks + 1) |= second_mask;
            }

            unsafe {
                blocks
                    .as_mut_ptr()
                    .add(block + 1)
                    .write_bytes(255, number_of_full_blocks);
            }
        } else {
            *get_mut(blocks, block) &= !first_mask;

            if last_block_len > 0 {
                let second_mask = *get_ref(set_bits_for_len, last_block_len);

                *get_mut(blocks, block + number_of_full_blocks + 1) &= !second_mask;
            }

            unsafe {
                blocks
                    .as_mut_ptr()
                    .add(block + 1)
                    .write_bytes(0, number_of_full_blocks);
            }
        }
    }
}

/// Precomputed lookup table for setting bits of a given length.
///
///
/// # Example
///
/// ```text
/// // On a 64-bit system:
/// assert_eq!(SET_BITS_FOR_LEN[0], 0);           // No bits are set
/// assert_eq!(SET_BITS_FOR_LEN[1], 1);           // First bit is set
/// assert_eq!(SET_BITS_FOR_LEN[3], 0b111);       // First 3 bits are set
/// assert_eq!(SET_BITS_FOR_LEN[64], usize::MAX); // All bits are set
/// ```
const SET_BITS_FOR_LEN: [usize; BITS_IN_USIZE + 1] = {
    let mut res = [0; BITS_IN_USIZE + 1];
    let mut curr = 0;

    while curr < BITS_IN_USIZE {
        let mut i = 0;
        let mut block = 0;

        while i <= curr {
            block |= 1 << i;

            i += 1;
        }

        res[curr + 1] = block;

        curr += 1;
    }

    res
};

/// Precomputed lookup table for setting bits of a given length.
///
///
/// # Example
///
/// ```text
/// // On a 64-bit system:
/// assert_eq!(UNSET_BITS_FOR_LEN[0], usize::MAX);           // All bits are set
/// assert_eq!(UNSET_BITS_FOR_LEN[1][0], 1);                 // Only the first bit is unset
/// assert_eq!(UNSET_BITS_FOR_LEN[1][1], 0);                 // Only the first bit is unset
/// assert_eq!(UNSET_BITS_FOR_LEN[64], 0);                   // No bits are set
/// ```
const UNSET_BITS_FOR_LEN: [usize; BITS_IN_USIZE + 1] = {
    let mut res = [0; BITS_IN_USIZE + 1];
    let mut curr = 0;

    while curr <= BITS_IN_USIZE {
        res[curr] = !SET_BITS_FOR_LEN[curr];

        curr += 1;
    }

    res
};

/// Set a range of bits to true.
///
/// This function sets all bits in the specified range to `true` using
/// optimized block operations. The operation is much more efficient than
/// setting bits individually, especially for large ranges.
///
/// # Panics
///
/// In debug builds, panics if `start + len` is out of bounds. In release
/// builds, bound checking is omitted for performance.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set_range, get};
///
/// let mut blocks = [0usize; 2];
/// set_range(&mut blocks, 10, 50);  // Set bits 10-59
///
/// for i in 10..60 {
///     assert!(get(&blocks, i));
/// }
///
/// assert!(!get(&blocks, 9));   // Before range is not set
/// assert!(!get(&blocks, 60));  // After range is not set
/// ```
pub const fn set_range(blocks: &mut [usize], start: usize, len: usize) {
    debug_assert!(
        start + len <= blocks.len() * BITS_IN_USIZE,
        "`start` + `len` is out of bounds",
    );

    update_range(blocks, start, len, &SET_BITS_FOR_LEN, true);
}

/// Set a range of bits to true, reporting out-of-bounds instead of panicking.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{try_set_range, get, BitError};
///
/// let mut blocks = [0usize; 1];
///
/// assert!(try_set_range(&mut blocks, 10, 50).is_ok());
/// assert!(get(&blocks, 59));
///
/// // Past the end of the blocks provided:
/// assert_eq!(try_set_range(&mut blocks, 10, 60), Err(BitError::OutOfBounds));
/// ```
pub const fn try_set_range(blocks: &mut [usize], start: usize, len: usize) -> Result<(), BitError> {
    if start + len > blocks.len() * BITS_IN_USIZE {
        return Err(BitError::OutOfBounds);
    }

    update_range(blocks, start, len, &SET_BITS_FOR_LEN, true);

    Ok(())
}

/// Set a range of bits to false.
///
/// This function clears all bits in the specified range to `false` using
/// optimized block operations. The operation is much more efficient than
/// clearing bits individually, especially for large ranges.
///
/// # Panics
///
/// In debug builds, panics if `start + len` is out of bounds. In release
/// builds, bound checking is omitted for performance.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{unset_range, get};
///
/// let mut blocks = [usize::MAX; 2];  // All bits set
///
/// unset_range(&mut blocks, 10, 50); // Clear bits 10-59
///
/// for i in 10..60 {
///     assert!(!get(&blocks, i));
/// }
///
/// assert!(get(&blocks, 9));   // Before range remains set
/// assert!(get(&blocks, 60));  // After range remains set
/// ```
pub const fn unset_range(blocks: &mut [usize], start: usize, len: usize) {
    debug_assert!(
        start + len <= blocks.len() * BITS_IN_USIZE,
        "`start` + `len` is out of bounds",
    );

    update_range(blocks, start, len, &SET_BITS_FOR_LEN, false);
}

/// Set a range of bits to false, reporting out-of-bounds instead of panicking.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{try_unset_range, get, BitError};
///
/// let mut blocks = [usize::MAX; 1];
///
/// assert!(try_unset_range(&mut blocks, 10, 50).is_ok());
/// assert!(!get(&blocks, 59));
///
/// // Past the end of the blocks provided:
/// assert_eq!(try_unset_range(&mut blocks, 10, 60), Err(BitError::OutOfBounds));
/// ```
pub const fn try_unset_range(blocks: &mut [usize], start: usize, len: usize) -> Result<(), BitError> {
    if start + len > blocks.len() * BITS_IN_USIZE {
        return Err(BitError::OutOfBounds);
    }

    update_range(blocks, start, len, &SET_BITS_FOR_LEN, false);

    Ok(())
}

/// Check if all bits in a range are set.
///
/// This function returns `true` if and only if every bit in the specified
/// range is set to `true`. The operation is optimized using precomputed
/// lookup tables and early termination for large ranges.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set_range, is_range_set};
///
/// let mut blocks = [0usize; 2];
///
/// // Initially no bits are set
/// assert!(!is_range_set(&blocks, 10, 50));
///
/// // An empty range is vacuously set
/// assert!(is_range_set(&blocks, 10, 0));
///
/// // Set the entire range
/// set_range(&mut blocks, 10, 50);
/// assert!(is_range_set(&blocks, 10, 50));
/// ```
pub const fn is_range_set(blocks: &[usize], start: usize, len: usize) -> bool {
    check_range(blocks, start, len, &SET_BITS_FOR_LEN, true)
}

/// Check if all bits in a range are unset.
///
/// This function returns `true` if and only if every bit in the specified
/// range is set to `false`. The operation is optimized using precomputed
/// lookup tables and early termination for large ranges.
///
/// # Performance
///
/// - Small ranges: O(n) where n is the number of affected blocks
/// - Large ranges: Early termination when a set bit is found
/// - Uses hardware-accelerated bit counting operations
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set_range, is_range_unset};
///
/// let mut blocks = [0usize; 2];
///
/// // Initially all bits are unset
/// assert!(is_range_unset(&blocks, 10, 50));
///
/// // Set some bits in the range
/// set_range(&mut blocks, 10, 25);  // Set first half
/// assert!(!is_range_unset(&blocks, 10, 50)); // No longer all unset
///
/// // Clear the range again
/// let blocks = [0usize; 2];
/// assert!(is_range_unset(&blocks, 10, 50)); // All unset again
/// ```
pub const fn is_range_unset(blocks: &[usize], start: usize, len: usize) -> bool {
    check_range(blocks, start, len, &SET_BITS_FOR_LEN, false)
}

/// Clamp a caller's bit length to what `blocks` can actually hold.
#[inline(always)]
const fn scan_end(blocks: &[usize], len: usize) -> usize {
    let capacity = blocks.len() * BITS_IN_USIZE;

    if len < capacity { len } else { capacity }
}

/// Find the first set bit in `start..len`, or `None` if there is none.
///
/// `len` is a **bit** count and is clamped to the capacity of `blocks`, so an
/// empty slice or an out-of-range `start` yields `None` rather than panicking.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set, first_set};
///
/// let mut blocks = [0usize; 2];
///
/// set(&mut blocks, 10);
/// set(&mut blocks, 80);
///
/// assert_eq!(first_set(&blocks, 0, 128), Some(10));
/// assert_eq!(first_set(&blocks, 11, 128), Some(80));
/// assert_eq!(first_set(&blocks, 81, 128), None);
///
/// // The search stops at `len`, even though bit 80 is physically set:
/// assert_eq!(first_set(&blocks, 11, 64), None);
/// ```
pub const fn first_set(blocks: &[usize], start: usize, len: usize) -> Option<usize> {
    let end = scan_end(blocks, len);

    if start >= end {
        return None;
    }

    let last_idx = block(end - 1);
    let mut block_idx = block(start);
    // Mask off everything before `start` so the first block scans from there.
    let mut word = blocks[block_idx] & UNSET_BITS_FOR_LEN[slot(start)];

    loop {
        if likely(word != 0) {
            let bit = word.trailing_zeros() as usize + block_idx * BITS_IN_USIZE;

            return if bit < end { Some(bit) } else { None };
        }

        block_idx += 1;
        if unlikely(block_idx > last_idx) {
            return None;
        }

        word = blocks[block_idx];
    }
}

/// Find the first unset bit in `start..len`, or `None` if every bit there is set.
///
/// `len` is a **bit** count and is clamped to the capacity of `blocks`, so an
/// empty slice or an out-of-range `start` yields `None` rather than panicking.
/// Containers layer their own "one past the end" policy on top of this.
///
/// # Example
///
/// ```rust
/// use utils::ranged_bitmap::base::{set_range, unset, first_unset};
///
/// let mut blocks = [0usize; 2];
///
/// set_range(&mut blocks, 0, 128);
/// unset(&mut blocks, 10);
/// unset(&mut blocks, 80);
///
/// assert_eq!(first_unset(&blocks, 0, 128), Some(10));
/// assert_eq!(first_unset(&blocks, 11, 128), Some(80));
/// assert_eq!(first_unset(&blocks, 81, 128), None);
///
/// // The search stops at `len`, even though bit 80 is physically clear:
/// assert_eq!(first_unset(&blocks, 11, 64), None);
/// ```
pub const fn first_unset(blocks: &[usize], start: usize, len: usize) -> Option<usize> {
    let end = scan_end(blocks, len);

    if start >= end {
        return None;
    }

    let last_idx = block(end - 1);
    let mut block_idx = block(start);
    // Mask *in* everything before `start` so it is never reported as unset.
    let mut word = blocks[block_idx] | SET_BITS_FOR_LEN[slot(start)];

    loop {
        if likely(word != usize::MAX) {
            let bit = word.trailing_ones() as usize + block_idx * BITS_IN_USIZE;

            return if bit < end { Some(bit) } else { None };
        }

        block_idx += 1;
        if unlikely(block_idx > last_idx) {
            return None;
        }

        word = blocks[block_idx];
    }
}

/// Internal function to check if a range meets a specific condition.
///
/// This function checks whether all bits in a range are either set or unset
/// based on the `is_set_check` parameter.
///
/// # Safety
///
/// In debug builds, this function will panic if the range is out of bounds.
/// In release builds, bound checking is omitted for performance.
const fn check_range(
    blocks: &[usize],
    start: usize,
    len: usize,
    check_bits_for_len: &[usize; BITS_IN_USIZE + 1],
    is_set_check: bool,
) -> bool {
    // An empty range trivially satisfies both checks.
    if len == 0 {
        return true;
    }

    debug_assert!(
        start + len <= blocks.len() * BITS_IN_USIZE,
        "`start` + `len` is out of bounds",
    );

    let mut ones = 0;

    // Three cases are possible:
    // 1. We need to check only one block;
    // 2. We need to check only two blocks;
    // 3. We need to check more than two blocks.
    // It looks obvious, like why did I write this?
    // Because each of these cases has its own algorithm.

    let (block, start_bit) = block_and_slot(start);
    let end = start_bit + len;

    if end <= BITS_IN_USIZE {
        // one block
        let mask = *get_ref(check_bits_for_len, len) << start_bit;

        ones += (*get_ref(blocks, block) & mask).count_ones();
    } else if end <= BITS_IN_USIZE * 2 {
        // two blocks
        let first_block_len = BITS_IN_USIZE - start_bit;
        let second_block_len = len - first_block_len;
        let first_mask = *get_ref(check_bits_for_len, first_block_len) << start_bit;
        let second_mask = *get_ref(check_bits_for_len, second_block_len);

        ones += (*get_ref(blocks, block) & first_mask).count_ones();
        ones += (*get_ref(blocks, block + 1) & second_mask).count_ones();
    } else {
        // many blocks
        let first_block_len = BITS_IN_USIZE - start_bit;
        let remaining = len - first_block_len;
        let number_of_full_blocks = remaining / BITS_IN_USIZE;
        let last_block_len = remaining % BITS_IN_USIZE;
        let first_mask = *get_ref(check_bits_for_len, first_block_len) << start_bit;

        ones += (*get_ref(blocks, block) & first_mask).count_ones();

        if last_block_len > 0 {
            let second_mask = *get_ref(check_bits_for_len, last_block_len);

            ones += (*get_ref(blocks, block + number_of_full_blocks + 1) & second_mask)
                .count_ones();
        }

        let mut i = 1;
        let end = 1 + number_of_full_blocks;

        if len <= 4096 {
            while i < end {
                ones += get_ref(blocks, block + i).count_ones();

                i += 1;
            }
        } else {
            while i < end {
                let ones_here = get_ref(blocks, block + i).count_ones();
                if is_set_check && ones_here < usize::BITS || !is_set_check && ones_here > 0 {
                    return false;
                }

                ones += ones_here;

                i += 1;
            }
        }
    }

    (is_set_check && ones as usize == len) || (!is_set_check && ones == 0)
}