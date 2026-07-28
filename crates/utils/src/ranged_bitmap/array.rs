//! Fixed-size, stack-allocated bitmap.
//!
//! [`BitmapArray`] holds a compile-time number of blocks and never grows: its
//! [`len`](BitmapArray::len) *is* its [`capacity`](BitmapArray::capacity), so
//! every bit it names exists from the moment it is created. See the
//! [macros module](super::bitmap_macros) for the vocabulary all the bitmaps share.
//!
//! # Performance
//!
//! - No heap allocation; the blocks are an inline array
//! - Range operations work a `usize` at a time rather than bit by bit

use super::base::{calculate_bits, BITS_IN_USIZE};

/// A fixed-size bitmap with range operations.
///
/// The bitmap is an array of `N` `usize` blocks, so `BitmapArray<4>` provides
/// `4 * usize::BITS` bits. Use [`calculate_capacity`] to convert a bit count
/// into `N`, or the [`fixed_bitmap!`] macro to do it for you.
///
/// Unlike the growable bitmaps, setting a bit out of range is a caller bug and
/// panics — there is nowhere to grow into. Use [`try_set`](Self::try_set) and
/// [`try_set_range`](Self::try_set_range) where that is a real possibility.
///
/// # Examples
///
/// ```rust
/// use utils::ranged_bitmap::{BitmapArray, base::calculate_capacity};
///
/// const N: usize = calculate_capacity(100);
///
/// let mut bitmap = BitmapArray::<N>::new();
///
/// // Every bit exists up front
/// assert_eq!(bitmap.len(), bitmap.capacity());
///
/// bitmap.set(0);
/// bitmap.set(99);
/// bitmap.set_range(10, 50);
///
/// assert!(bitmap.get(0));
/// assert!(bitmap.get(99));
/// assert!(bitmap.is_range_set(10, 50));
///
/// assert_eq!(bitmap.count_ones(), 52); // 2 individual + 50 range
/// ```
///
/// [`calculate_capacity`]: super::base::calculate_capacity
/// [`fixed_bitmap!`]: crate::fixed_bitmap
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitmapArray<const N: usize> {
    blocks: [usize; N],
}

impl<const N: usize> BitmapArray<N> {
    /// Creates a bitmap with all bits clear.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use utils::ranged_bitmap::BitmapArray;
    ///
    /// let bitmap = BitmapArray::<2>::new();
    ///
    /// assert_eq!(bitmap.count_ones(), 0);
    /// assert_eq!(bitmap.count_zeros(), 2 * usize::BITS as usize);
    /// ```
    pub const fn new() -> Self {
        Self { blocks: [0; N] }
    }

    /// Creates a bitmap with all bits set.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use utils::ranged_bitmap::BitmapArray;
    ///
    /// let bitmap = BitmapArray::<2>::filled();
    ///
    /// assert_eq!(bitmap.count_zeros(), 0);
    /// assert!(bitmap.is_range_set(0, bitmap.len()));
    /// ```
    pub const fn filled() -> Self {
        Self { blocks: [usize::MAX; N] }
    }

    /// Returns the number of bits in the bitmap.
    ///
    /// Fixed at `N * usize::BITS`, and always equal to
    /// [`capacity`](Self::capacity).
    ///
    /// # Examples
    ///
    /// ```rust
    /// use utils::ranged_bitmap::BitmapArray;
    ///
    /// let bitmap = BitmapArray::<2>::new();
    ///
    /// assert_eq!(bitmap.len(), 2 * usize::BITS as usize);
    /// assert_eq!(bitmap.len(), bitmap.capacity());
    /// ```
    #[inline]
    pub const fn len(&self) -> usize {
        calculate_bits(N)
    }

    /// The bitmap's bit count, available without a value.
    pub const BITS: usize = N * BITS_IN_USIZE;

    crate::bitmap_read!(blocks);
    crate::bitmap_write!(blocks);
    crate::bitmap_fixed!(blocks);
}

impl<const N: usize> Default for BitmapArray<N> {
    fn default() -> Self {
        Self::new()
    }
}
