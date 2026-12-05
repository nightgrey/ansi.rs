//! Bitmap with inline storage that spills to the heap.
//!
//! [`SmallBitmapVec`] behaves exactly like [`BitmapVec`](super::BitmapVec) but
//! keeps its first `N` words on the stack. See the
//! [`super::base`] for the `len` / `capacity` / `blocks`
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
//! bitmap.set(100..150);
//!
//! assert!(bitmap.get(10));
//! assert!(bitmap.get(125));
//! ```

use super::base::calculate_capacity;
use smallvec::SmallVec;

/// A bitmap that stores its first `N` `usize` blocks inline.
///
/// `N` is a count of **blocks**, not bits — `SmallBitmapVec<4>` holds
/// `4 * usize::BITS` bits before spilling. The [`small_bitmap!`] macro takes
/// bits and does the conversion for you.
///
/// # Sizing
///
/// - [`len`](Self::len) is the number of bits the bitmap logically holds
/// - [`capacity`](Self::capacity) is `count() * usize::BITS`
/// - [`count`](Self::count) is the number of `usize` words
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
/// bitmap.set(100..150);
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
        Self {
            data: SmallVec::new(),
            len: 0,
        }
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
        let blocks = calculate_capacity(bits);
        // `SmallVec::with_capacity` only reserves; this container derives
        // `count`/`capacity` from the block *length*, so the reserved blocks
        // have to exist as zeroed elements too.
        let mut data = SmallVec::with_capacity(blocks);

        data.resize(blocks, 0);

        Self { data, len: 0 }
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
    crate::bitmap_write_common!(data);
    crate::bitmap_write_variable!(data);
    crate::bitmap_ops!(data);
}

crate::bitmap_ops!(const impl SmallBitmapVec<N>);
crate::bitmap_read!(impl<const N: usize> SmallBitmapVec<N>);

impl<const N: usize> Default for SmallBitmapVec<N> {
    fn default() -> Self {
        Self::new()
    }
}
/// Builds a bitmap from raw blocks, with `len` set to the blocks' full capacity.
///
/// The blocks are taken as-is: any bit inside them is preserved. See
/// [`BitmapVec`](super::BitmapVec)'s impls for why these are concrete rather
/// than one `impl<T: AsRef<[usize]>>`.
impl<const N: usize> From<&[usize]> for SmallBitmapVec<N> {
    #[inline]
    fn from(value: &[usize]) -> Self {
        Self {
            data: SmallVec::from_iter(value.iter().copied()),
            len: value.len() * usize::BITS as usize,
        }
    }
}

impl<const N: usize> From<Vec<usize>> for SmallBitmapVec<N> {
    #[inline]
    fn from(value: Vec<usize>) -> Self {
        Self {
            len: value.len() * usize::BITS as usize,
            data: SmallVec::from_iter(value.iter().copied()),
        }
    }
}

impl<const N: usize, const M: usize> From<[usize; M]> for SmallBitmapVec<N> {
    #[inline]
    fn from(value: [usize; M]) -> Self {
        Self::from(value.as_slice())
    }
}

impl<const N: usize, const M: usize> From<&[usize; M]> for SmallBitmapVec<N> {
    #[inline]
    fn from(value: &[usize; M]) -> Self {
        Self::from(value.as_slice())
    }
}
impl<const N: usize> FromIterator<bool> for SmallBitmapVec<N> {
    fn from_iter<I: IntoIterator<Item = bool>>(iter: I) -> Self {
        let mut bitmap = Self::new();

        bitmap.extend(iter);

        bitmap
    }
}

impl<const N: usize> Extend<bool> for SmallBitmapVec<N> {
    fn extend<I: IntoIterator<Item = bool>>(&mut self, iter: I) {
        let iter = iter.into_iter();

        self.reserve(self.len() + iter.size_hint().0);

        for bit in iter {
            self.push(bit);
        }
    }
}

impl<'a, const N: usize> IntoIterator for &'a SmallBitmapVec<N> {
    type Item = bool;
    type IntoIter = super::base::Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<const N: usize> IntoIterator for SmallBitmapVec<N> {
    type Item = bool;
    type IntoIter = IntoIter<N>;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter {
            pos: 0,
            bitmap: self,
        }
    }
}

/// Owning iterator over a [`SmallBitmapVec`]'s bits, low bit first.
///
/// Created by `IntoIterator`; see [`SmallBitmapVec::iter`] to borrow instead.
pub struct IntoIter<const N: usize> {
    bitmap: SmallBitmapVec<N>,
    pos: usize,
}

impl<const N: usize> Iterator for IntoIter<N> {
    type Item = bool;

    #[inline]
    fn next(&mut self) -> Option<bool> {
        if self.pos >= self.bitmap.len() {
            return None;
        }

        let value = self.bitmap.get(self.pos);
        self.pos += 1;

        Some(value)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.bitmap.len() - self.pos;

        (remaining, Some(remaining))
    }
}

impl<const N: usize> ExactSizeIterator for IntoIter<N> {}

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
