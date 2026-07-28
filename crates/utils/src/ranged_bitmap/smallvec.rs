//! Bitmap with inline storage that spills to the heap.
//!
//! [`SmallBitmapVec`] behaves exactly like [`BitmapVec`](super::BitmapVec) but
//! keeps its first `N` words on the stack. See the
//! [macros module](super::bitmap_macros) for the `len` / `capacity` / `blocks`
//! vocabulary all the bitmaps share.
//!
//! # Examples
//!
//! ```rust
//! use utils::ranged_bitmap::SmallBitmapVec;
//!
//! // Four words inline: 256 bits before this touches the heap
//! let mut bitmap = SmallBitmapVec::<4>::new();
//!
//! bitmap.set(10);
//! bitmap.set_range(100, 50);
//!
//! assert!(bitmap.get(10));
//! assert!(bitmap.get(125));
//! ```

use smallvec::SmallVec;

use super::base::calculate_capacity;

/// A bitmap that stores its first `N` `usize` blocks inline.
///
/// `N` is a count of **blocks**, not bits — `SmallBitmapVec<4>` holds
/// `4 * usize::BITS` bits before spilling. The [`small_bitmap!`] macro takes
/// bits and does the conversion for you.
///
/// # Sizing
///
/// - [`len`](Self::len) is the number of bits the bitmap logically holds
/// - [`capacity`](Self::capacity) is `blocks() * usize::BITS`
/// - [`blocks`](Self::blocks) is the number of `usize` words
///
/// Every bit at or past `len` is guaranteed clear.
///
/// # Examples
///
/// ```rust
/// use utils::ranged_bitmap::SmallBitmapVec;
///
/// let mut bitmap = SmallBitmapVec::<2>::new();
///
/// bitmap.set(10);
/// bitmap.set(20);
/// bitmap.set_range(100, 50);
///
/// assert!(bitmap.get(10));
/// assert!(bitmap.get(125));
/// assert!(!bitmap.get(200));
///
/// assert_eq!(bitmap.count_ones(), 52);
/// assert_eq!(bitmap.len(), 150);
/// ```
///
/// [`small_bitmap!`]: crate::small_bitmap
#[derive(Debug, Clone)]
pub struct SmallBitmapVec<const N: usize> {
    data: SmallVec<usize, N>,
    /// Logical bit count. Invariant: every bit at or past this is zero.
    len: usize,
}

impl<const N: usize> SmallBitmapVec<N> {
    /// Creates a new empty bitmap.
    ///
    /// Never allocates: the first `N` blocks live inline.
    ///
    /// # Examples
    ///
    /// ```
    /// use utils::ranged_bitmap::SmallBitmapVec;
    ///
    /// let bitmap = SmallBitmapVec::<4>::new();
    ///
    /// assert_eq!(bitmap.len(), 0);
    /// assert_eq!(bitmap.count_ones(), 0);
    /// ```
    #[inline]
    pub const fn new() -> Self {
        Self { data: SmallVec::new(), len: 0 }
    }

    /// Creates an empty bitmap with room for at least `bits` bits.
    ///
    /// # Examples
    ///
    /// ```
    /// use utils::ranged_bitmap::SmallBitmapVec;
    ///
    /// let bitmap = SmallBitmapVec::<4>::with_capacity(100);
    ///
    /// assert_eq!(bitmap.len(), 0);
    /// assert!(bitmap.capacity() >= 100);
    /// ```
    pub fn with_capacity(bits: usize) -> Self {
        Self {
            data: smallvec::smallvec![0; calculate_capacity(bits)],
            len: 0,
        }
    }

    /// Returns the number of bits in the bitmap.
    ///
    /// # Examples
    ///
    /// ```
    /// use utils::ranged_bitmap::SmallBitmapVec;
    ///
    /// let mut bitmap = SmallBitmapVec::<4>::new();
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
    #[inline]
    fn reserve_blocks(&mut self, blocks: usize) {
        if blocks > self.data.len() {
            self.data.resize(blocks, 0);
        }
    }

    crate::bitmap_read!(data);
    crate::bitmap_write!(data);
    crate::bitmap_grow!(data);
}

impl<const N: usize> Default for SmallBitmapVec<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> FromIterator<bool> for SmallBitmapVec<N> {
    fn from_iter<I: IntoIterator<Item = bool>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let mut bitmap = Self::with_capacity(iter.size_hint().0);

        for bit in iter {
            bitmap.push(bit);
        }

        bitmap
    }
}

impl<const N: usize> PartialEq for SmallBitmapVec<N> {
    fn eq(&self, other: &Self) -> bool {
        // See `BitmapVec::eq`: equal contents may sit in different allocations.
        if self.len != other.len {
            return false;
        }

        let shared = self.data.len().min(other.data.len());

        self.data[..shared] == other.data[..shared]
            && self.data[shared..].iter().all(|&w| w == 0)
            && other.data[shared..].iter().all(|&w| w == 0)
    }
}

impl<const N: usize> Eq for SmallBitmapVec<N> {}
