//! Heap-allocated bitmap that grows on demand.
//!
//! [`BitmapVec`] is the growable flavour: setting a bit past the end extends
//! the bitmap rather than panicking. See the [macros module](super::bitmap_macros) for
//! the `len` / `capacity` / `blocks` vocabulary all the bitmaps share.
//!
//! # Examples
//!
//! ```rust
//! use utils::ranged_bitmap::BitmapVec;
//!
//! let mut bitmap = BitmapVec::new();
//!
//! bitmap.set(1000); // Automatically grows to accommodate bit 1000
//!
//! assert!(bitmap.get(1000));
//! assert_eq!(bitmap.len(), 1001);
//! ```

extern crate alloc;

use alloc::boxed::Box;
use alloc::vec;

use super::base::calculate_capacity;

/// A bitmap backed by a boxed slice that grows as bits are set.
///
/// # Sizing
///
/// - [`len`](Self::len) is the number of bits the bitmap logically holds. It
///   grows when you set a bit past the end.
/// - [`capacity`](Self::capacity) is how many bits fit without reallocating,
///   always `blocks() * usize::BITS`.
/// - [`blocks`](Self::blocks) is the number of `usize` words allocated.
///
/// Every bit at or past `len` is guaranteed clear.
///
/// # Performance
///
/// - Growing reallocates; subsequent operations are O(1)
/// - Range operations work a `usize` at a time rather than bit by bit
///
/// # Examples
///
/// ```rust
/// use utils::ranged_bitmap::BitmapVec;
///
/// let mut bitmap = BitmapVec::new();
///
/// // Set individual bits
/// bitmap.set(10);
/// bitmap.set(20);
///
/// // Set ranges — automatically grows if needed
/// bitmap.set_range(100, 50);
///
/// // Check bits
/// assert!(bitmap.get(10));
/// assert!(bitmap.get(125));
/// assert!(!bitmap.get(200));
///
/// // Count bits
/// assert_eq!(bitmap.count_ones(), 52);
/// assert_eq!(bitmap.len(), 150);
/// assert_eq!(bitmap.count_zeros(), 150 - 52);
/// ```
#[derive(Clone, Debug)]
pub struct BitmapVec {
    pub(super) data: Box<[usize]>,
    /// Logical bit count. Invariant: every bit at or past this is zero.
    len: usize,
}

impl BitmapVec {
    /// Creates a new empty bitmap.
    ///
    /// Does not allocate; the bitmap grows as bits are set.
    ///
    /// # Examples
    ///
    /// ```
    /// use utils::ranged_bitmap::BitmapVec;
    ///
    /// let bitmap = BitmapVec::new();
    ///
    /// assert_eq!(bitmap.len(), 0);
    /// assert_eq!(bitmap.capacity(), 0);
    /// assert_eq!(bitmap.count_ones(), 0);
    /// ```
    #[inline]
    pub fn new() -> Self {
        Self { data: Vec::new().into_boxed_slice(), len: 0 }
    }

    /// Creates an empty bitmap with room for at least `bits` bits.
    ///
    /// The bitmap is still empty — this only pre-allocates.
    ///
    /// # Examples
    ///
    /// ```
    /// use utils::ranged_bitmap::BitmapVec;
    ///
    /// let bitmap = BitmapVec::with_capacity(100);
    ///
    /// assert_eq!(bitmap.len(), 0);
    /// assert!(bitmap.capacity() >= 100);
    /// assert_eq!(bitmap.blocks(), 2); // 100 bits rounds up to 2 words
    ///
    /// // No bits requested, nothing allocated
    /// assert_eq!(BitmapVec::with_capacity(0).blocks(), 0);
    /// ```
    pub fn with_capacity(bits: usize) -> Self {
        Self {
            data: vec![0; calculate_capacity(bits)].into_boxed_slice(),
            len: 0,
        }
    }

    /// Returns the number of bits in the bitmap.
    ///
    /// # Examples
    ///
    /// ```
    /// use utils::ranged_bitmap::BitmapVec;
    ///
    /// let mut bitmap = BitmapVec::new();
    /// assert_eq!(bitmap.len(), 0);
    ///
    /// bitmap.set(10);
    /// assert_eq!(bitmap.len(), 11); // bits 0..=10
    /// ```
    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Grows the allocation to at least `blocks` words, preserving contents.
    ///
    /// New words are zeroed, which is what keeps bits past `len` clear.
    fn reserve_blocks(&mut self, blocks: usize) {
        if blocks <= self.data.len() {
            return;
        }

        let mut grown = vec![0; blocks];

        grown[..self.data.len()].copy_from_slice(&self.data);

        self.data = grown.into_boxed_slice();
    }

    crate::bitmap_read!(data);
    crate::bitmap_write!(data);
    crate::bitmap_grow!(data);
}

impl Default for BitmapVec {
    fn default() -> Self {
        Self::new()
    }
}

impl FromIterator<bool> for BitmapVec {
    fn from_iter<I: IntoIterator<Item = bool>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut bitmap = Self::with_capacity(iter.size_hint().0);

        for bit in iter {
            bitmap.push(bit);
        }

        bitmap
    }
}

impl PartialEq for BitmapVec {
    fn eq(&self, other: &Self) -> bool {
        // Blocks past `len` are zero on both sides by the invariant, but the
        // two may have different allocations, so compare the shared prefix and
        // require the rest to be empty.
        if self.len != other.len {
            return false;
        }

        let shared = self.data.len().min(other.data.len());

        self.data[..shared] == other.data[..shared]
            && self.data[shared..].iter().all(|&w| w == 0)
            && other.data[shared..].iter().all(|&w| w == 0)
    }
}

impl Eq for BitmapVec {}
