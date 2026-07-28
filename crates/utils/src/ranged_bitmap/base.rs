//! Base module containing core bitmap operations and utilities.
//!
//! This module provides low-level bitmap operations that serve
//! as the foundation for the higher-level `FixedBitMap` interface. All operations
//! are optimized for performance with aggressive inlining and precomputed
//! lookup tables.
//!
//! # Performance Characteristics
//!
//! - Individual bit operations: O(1) with single memory access
//! - Range operations: O(n) where n is the number of blocks affected
//! - Full block operations use memset-like optimizations
//! - All functions are const and marked `#[inline(always)]`
//!
//! # Units
//!
//! Every function here takes **bit** indices and **bit** lengths; the only
//! place `usize` words ("blocks") are counted is [`calculate_capacity`] and
//! the `blocks.len()` bounds checks. Mixing the two up is the one mistake
//! this module is built to make loud, so the debug assertions all compare
//! against `blocks.len() * BITS_IN_USIZE`.
//!
//! # Safety
//!
//! All functions perform bound checking in debug builds. In release builds,
//! bounds are elided for maximum performance. Callers must ensure valid indices.

use std::ops::Range;
use orengine_utils::hints::{likely, unlikely};
use thiserror::Error;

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