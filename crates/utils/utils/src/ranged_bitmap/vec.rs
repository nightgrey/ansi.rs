//! Heap-allocated bitmap that grows on demand.
//!
//! [`BitmapVec`] is the growable flavour: setting a bit past the end extends
//! the bitmap rather than panicking. See the [`super::base`] module for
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

use super::base::calculate_capacity;

/// A bitmap backed by a `Vec<usize>` that grows as bits are set.
///
/// # Sizing
///
/// - [`len`](Self::len) is the number of bits the bitmap logically holds. It
///   grows when you set a bit past the end.
/// - [`capacity`](Self::capacity) is how many bits fit without reallocating,
///   always `count() * usize::BITS`.
/// - [`count`](Self::count) is the number of `usize` words allocated.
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
/// bitmap.set(100..150);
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
///
/// # Indexing
///
/// Every bit-addressing method takes a bit or any range shape, so there are no
/// separate `_range` methods:
///
/// ```rust
/// use utils::ranged_bitmap::BitmapVec;
///
/// let mut bitmap = BitmapVec::new();
///
/// bitmap.set(5);         // one bit
/// bitmap.set(10..20);    // half-open
/// bitmap.set(30..=39);   // inclusive
/// bitmap.set(..3);       // from the start
///
/// assert!(bitmap.is_set(10..20));
/// assert!(bitmap.is_unset(20..30));
///
/// bitmap.unset(..);      // everything that exists, length unchanged
///
/// assert_eq!(bitmap.count_ones(), 0);
/// assert_eq!(bitmap.len(), 40);
/// ```
///
/// # Iteration
///
/// [`iter`](Self::iter) walks every bit as a `bool`;
/// [`iter_ones`](Self::iter_ones) yields the *positions* of set bits a word at
/// a time, which is far cheaper on sparse data:
///
/// ```rust
/// use utils::ranged_bitmap::BitmapVec;
///
/// let mut bitmap = BitmapVec::new();
///
/// bitmap.set(1);
/// bitmap.set(70);
///
/// assert_eq!(bitmap.iter_ones().collect::<Vec<_>>(), vec![1, 70]);
/// assert_eq!(bitmap.ranges().collect::<Vec<_>>(), vec![1..2, 70..71]);
///
/// // Round-trips through the iterator traits
/// let copy: BitmapVec = bitmap.iter().collect();
/// assert_eq!(copy, bitmap);
///
/// for bit in &bitmap { let _: bool = bit; }
/// ```
///
/// # Set operations
///
/// Available as methods, as in-place `_with` forms, and as operators. Results
/// take the tightest length that can hold a set bit — `max` for union and
/// symmetric difference, `min` for intersection, the left side's for
/// difference:
///
/// ```rust
/// use utils::ranged_bitmap::BitmapVec;
///
/// let a: BitmapVec = [true, true, false, false].into_iter().collect();
/// let b: BitmapVec = [false, true, true].into_iter().collect();
///
/// assert_eq!((&a | &b).iter().collect::<Vec<_>>(), vec![true, true, true, false]);
/// assert_eq!((&a & &b).iter().collect::<Vec<_>>(), vec![false, true, false]);
/// assert_eq!((&a - &b).iter().collect::<Vec<_>>(), vec![true, false, false, false]);
/// assert_eq!((&a ^ &b).iter().collect::<Vec<_>>(), vec![true, false, true, false]);
///
/// // Lengths follow the rule above
/// assert_eq!((&a | &b).len(), 4); // max
/// assert_eq!((&a & &b).len(), 3); // min
/// assert_eq!((&a - &b).len(), 4); // a's
///
/// assert!(!a.is_disjoint(&b));
/// assert!((&a & &b).is_subset(&a));
/// ```
#[derive(Clone, Debug)]
pub struct BitmapVec {
    pub(super) data: Vec<usize>,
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
        Self {
            data: Vec::new(),
            len: 0,
        }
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
    /// assert_eq!(bitmap.count(), 2); // 100 bits rounds up to 2 words
    ///
    /// // No bits requested, nothing allocated
    /// assert_eq!(BitmapVec::with_capacity(0).count(), 0);
    /// ```
    pub fn with_capacity(bits: usize) -> Self {
        Self {
            data: vec![0; calculate_capacity(bits)],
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

        self.data = grown;
    }

    crate::bitmap_read!(data);
    crate::bitmap_write_common!(data);
    crate::bitmap_write_variable!(data);
    crate::bitmap_ops!(data);
}
crate::bitmap_read!(impl BitmapVec);
crate::bitmap_ops!(impl BitmapVec);

impl Default for BitmapVec {
    fn default() -> Self {
        Self::new()
    }
}

/// Builds a bitmap from raw blocks, with `len` set to the blocks' full capacity.
///
/// The blocks are taken as-is: any bit inside them is preserved.
///
/// These are deliberately concrete impls rather than one
/// `impl<T: AsRef<[usize]>> From<T>`. A blanket impl over a bare type parameter
/// collides with `smallvec`'s `From<SmallVec<..>> for Vec<..>` under the current
/// coherence rules, and it would also rule out every other `From` impl a caller
/// might want.
impl From<&[usize]> for BitmapVec {
    #[inline]
    fn from(value: &[usize]) -> Self {
        Self {
            data: Vec::from(value),
            len: value.len() * usize::BITS as usize,
        }
    }
}

impl From<Vec<usize>> for BitmapVec {
    #[inline]
    fn from(value: Vec<usize>) -> Self {
        Self {
            len: value.len() * usize::BITS as usize,
            data: value,
        }
    }
}

impl<const N: usize> From<[usize; N]> for BitmapVec {
    #[inline]
    fn from(value: [usize; N]) -> Self {
        Self::from(value.as_slice())
    }
}

impl<const N: usize> From<&[usize; N]> for BitmapVec {
    #[inline]
    fn from(value: &[usize; N]) -> Self {
        Self::from(value.as_slice())
    }
}

impl FromIterator<bool> for BitmapVec {
    fn from_iter<I: IntoIterator<Item = bool>>(iter: I) -> Self {
        let mut bitmap = Self::new();

        bitmap.extend(iter);

        bitmap
    }
}

impl Extend<bool> for BitmapVec {
    fn extend<I: IntoIterator<Item = bool>>(&mut self, iter: I) {
        let iter = iter.into_iter();

        self.reserve(self.len() + iter.size_hint().0);

        for bit in iter {
            self.push(bit);
        }
    }
}

impl<'a> IntoIterator for &'a BitmapVec {
    type Item = bool;
    type IntoIter = super::base::Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for BitmapVec {
    type Item = bool;
    type IntoIter = IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter {
            pos: 0,
            bitmap: self,
        }
    }
}

/// Owning iterator over a [`BitmapVec`]'s bits, low bit first.
///
/// Created by `IntoIterator`; see [`BitmapVec::iter`] to borrow instead.
pub struct IntoIter {
    bitmap: BitmapVec,
    pos: usize,
}

impl Iterator for IntoIter {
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

impl ExactSizeIterator for IntoIter {}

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
