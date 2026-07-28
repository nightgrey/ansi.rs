use derive_more::{AsMut, AsRef, Deref, DerefMut, Index, IndexMut};
use orengine_utils::hints::unlikely;
use crate::{base};
use crate::base::{block_and_slot, unset, clear_range, count_ones, count_zeroes, get, is_range_set, is_range_unset, set, set_range, try_set, BitError, BITS_IN_USIZE};



macro_rules! impl_bits {
    () => {
        /// Gets the value of a bit.
        ///
        /// Returns `false` for bits beyond current capacity.
        ///
        /// # Examples
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        ///
        /// assert!(!bitmap.get(100)); // Beyond capacity, returns false
        ///
        /// bitmap.set(100);
        ///
        /// assert!(bitmap.get(100));
        /// ```
        #[inline]
        pub fn get(&self, bit: usize) -> bool {
            let (block, _) = block_and_slot(bit);
            if block < self.0.len() {
                get(&self.0, bit)
            } else {
                false
            }
        }
        
        /// Counts the number of set bits in the bitmap.
        ///
        /// # Examples
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        ///
        /// bitmap.set(10);
        /// bitmap.set(20);
        ///
        /// assert_eq!(bitmap.count_ones(), 2);
        /// ```
        #[inline]
        pub fn count_ones(&self) -> usize {
            count_ones(&self.0)
        }
        
        /// Counts the number of clear bits in the bitmap
        ///
        /// # Examples
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        ///
        /// bitmap.set_range(0, 10);
        ///
        /// // count_zeros counts all zeros in the allocated len, not just the set range
        /// assert_eq!(bitmap.count_zeros(), bitmap.capacity() - 10);
        /// ```
        #[inline]
        pub fn count_zeros(&self) -> usize {
            count_zeroes(&self.0)
        }
        
        /// Iterates over a range of bits, returning (position, value) pairs.
        ///
        /// For bits beyond current capacity, the value is always `false`.
        ///
        /// # Examples
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        ///
        /// bitmap.set(5);
        /// bitmap.set(7);
        ///
        /// let bits: Vec<_> = bitmap[4..4].collect();
        ///
        /// assert_eq!(bits, vec![(4, false), (5, true), (6, false), (7, true)]);
        /// ```
        pub fn iter(&self) -> base::Iter<'_> {
            base::Iter::new(self)
        }
        
        /// Checks if all bits in a range are set to 1.
        ///
        /// For bits beyond current capacity, they are considered unset.
        ///
        /// # Examples
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        ///
        /// bitmap.set_range(10, 5);
        ///
        /// assert!(bitmap.check_range_is_set(10, 5));
        /// assert!(!bitmap.check_range_is_set(10, 6)); // Bit 15 is not set
        /// ```
        #[inline]
        pub fn is_range_set(&self, start: usize, len: usize) -> bool {
            if len == 0 {
                return true;
            }
        
            let end_bit = start + len;
            let capacity = self.capacity();
        
            if end_bit > capacity {
                return false;
            }
        
            is_range_set(&self.0, start, len)
        }
        
        /// Checks if all bits in a range are clear to 0.
        ///
        /// For bits beyond current capacity, they are considered clear.
        ///
        /// # Examples
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        ///
        /// bitmap.set_range(10, 5);
        ///
        /// assert!(bitmap.check_range_is_unset(0, 10));
        /// assert!(!bitmap.check_range_is_unset(10, 5));
        /// ```
        #[inline]
        pub fn is_range_unset(&self, start: usize, len: usize) -> bool {
            if len == 0 {
                return true;
            }
        
            let end_bit = start + len;
            let capacity = self.capacity();
        
            let actual_len = if end_bit > capacity {
                if start >= capacity {
                    return true; // Range starts beyond capacity, all bits are considered clear
                }
        
                capacity - start
            } else {
                len
            };
        
            is_range_unset(&self.0, start, actual_len)
        }
        
        /// Find the first set bit starting from the specified offset.
        ///
        /// Searches the bitmap beginning at `start` (**inclusive**) and returns the
        /// index of the first bit whose value is `true`.
        ///
        /// If no set bit exists at or after `start`, this function returns `None`.
        ///
        /// The search is optimized to process words, not individual bits,
        /// making it fast enough for expected sizes of bit maps.
        ///
        /// If `start` is greater than [`capacity`](Self::capacity), this function returns `None`.
        ///
        /// # Example
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        ///
        /// bitmap.set(0);
        /// bitmap.set(1);
        /// bitmap.set(10);
        /// bitmap.set(42);
        /// bitmap.set(80);
        /// bitmap.set(300);
        ///
        /// assert_eq!(bitmap.first_from(0), Some(0));
        /// assert_eq!(bitmap.first_from(1), Some(1));
        /// assert_eq!(bitmap.first_from(2), Some(10));
        /// assert_eq!(bitmap.first_from(11), Some(42));
        /// assert_eq!(bitmap.first_from(43), Some(80));
        /// assert_eq!(bitmap.first_from(81), Some(300));
        /// assert_eq!(bitmap.first_from(300), Some(300));
        /// assert_eq!(bitmap.first_from(301), None);
        /// assert_eq!(bitmap.first_from(1000), None);
        /// ```
        pub fn first_set(&self, start: usize) -> Option<usize> {
            if unlikely(start > self.capacity()) {
                return None;
            }
        
            base::first_set(&self.0, start)
        }
        
        /// Find the first unset bit starting from the specified offset.
        ///
        /// Searches the bitmap beginning at `start` (**inclusive**) and returns the
        /// index of the first bit whose value is `false`.
        ///
        /// If no unset bit exists at or after `start`, this function returns `None`.
        ///
        /// The search is optimized to process words, not individual bits,
        /// making it fast enough for expected sizes of bit maps.
        ///
        /// If `start` is greater than [`capacity`](Self::capacity), this function returns `Some(start)`.
        ///
        /// # Example
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        /// bitmap.set_range(0, 8 * usize::BITS as usize);
        ///
        /// bitmap.clear(0);
        /// bitmap.clear(1);
        /// bitmap.clear(10);
        /// bitmap.clear(42);
        /// bitmap.clear(80);
        /// bitmap.clear(300);
        ///
        /// assert_eq!(bitmap.first_unset_bit_from_offset(0), Some(0));
        /// assert_eq!(bitmap.first_unset_bit_from_offset(1), Some(1));
        /// assert_eq!(bitmap.first_unset_bit_from_offset(2), Some(10));
        /// assert_eq!(bitmap.first_unset_bit_from_offset(11), Some(42));
        /// assert_eq!(bitmap.first_unset_bit_from_offset(43), Some(80));
        /// assert_eq!(bitmap.first_unset_bit_from_offset(81), Some(300));
        /// assert_eq!(bitmap.first_unset_bit_from_offset(300), Some(300));
        /// assert_eq!(bitmap.first_unset_bit_from_offset(301), None);
        /// assert_eq!(bitmap.first_unset_bit_from_offset(1000), Some(1000));
        /// ```
        pub fn first_unset(&self, start: usize) -> Option<usize> {
            if unlikely(start > self.capacity()) {
                return Some(start);
            }
        
            base::first_unset(&self.0, start)
        }
        
        /// Returns the current capacity in bits.
        ///
        /// This is the highest bit position that can be accessed without growing.
        ///
        /// # Examples
        ///
        /// ```rust
        /// use ranged_bitmap::Bitty;
        ///
        /// let mut bitmap = Bitty::new();
        /// assert_eq!(bitmap.capacity(), 0);
        ///
        /// bitmap.set(100);
        /// assert!(bitmap.capacity() >= 100);
        /// ```
        #[inline]
        pub fn capacity(&self) -> usize {
            self.0.len() * BITS_IN_USIZE
        }
        
        /// Returns the number of allocated len.
        ///
        /// Each block is `usize` bits (typically 64 bits).
        #[inline]
        pub fn len(&self) -> usize {
            self.0.len()
        }
    };
}

#[derive(Deref, Index, IndexMut, AsRef, AsMut)]
#[as_ref(forward)]
#[as_mut(forward)]
#[repr(transparent)]
pub struct Bits(pub [usize]);

impl Bits {
    /// Creates a new Bits.
    #[inline]
    pub const fn new(slice: &[usize]) -> &Self {
        unsafe { std::mem::transmute(slice) }
    }

    impl_bits!();
}

#[derive(Deref, DerefMut, Index, IndexMut, AsRef, AsMut)]
#[as_ref(forward)]
#[as_mut(forward)]
#[repr(transparent)]
pub struct BitsMut(pub [usize]);

impl BitsMut {
    /// Creates a new Bits.
    #[inline]
    pub const fn new(slice: &mut [usize]) -> &mut Self {
        unsafe { std::mem::transmute(slice) }
    }


    impl_bits!();

    /// Sets a bit to 1.
    ///
    /// Automatically grows the bitmap if the bit is beyond current capacity.
    /// For small bitmaps, this operation is completely stack-based.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use ranged_bitmap::Bitty;
    ///
    /// let mut bitmap = Bitty::new();
    ///
    /// bitmap.set(42);
    ///
    /// assert!(bitmap.get(42));
    /// ```
    #[inline]
    pub fn try_set(&mut self, bit: usize) -> Result<(), BitError> {
        try_set(&mut self.0, bit)
    }


    /// Sets a bit to 1.
    ///
    /// Automatically grows the bitmap if the bit is beyond current capacity.
    /// For small bitmaps, this operation is completely stack-based.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use ranged_bitmap::Bitty;
    ///
    /// let mut bitmap = Bitty::new();
    ///
    /// bitmap.set(42);
    ///
    /// assert!(bitmap.get(42));
    /// ```
    #[inline]
    pub fn set(&mut self, bit: usize) {
        set(&mut self.0, bit);
    }

    /// Unsets a bit to 0.
    ///
    /// If the bit is beyond current capacity, this operation does nothing.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use ranged_bitmap::Bitty;
    ///
    /// let mut bitmap = Bitty::new();
    ///
    /// bitmap.set(42);
    /// bitmap.clear(42);
    ///
    /// assert!(!bitmap.get(42));
    /// ```
    #[inline]
    pub fn unset(&mut self, bit: usize) {
        let (block, _) = block_and_slot(bit);
        if block < self.0.len() {
            unset(&mut self.0, bit);
        }
    }

    /// Sets all bits in a range to 1.
    ///
    /// Automatically grows the bitmap if the range extends beyond current capacity.
    /// For small ranges, this avoids heap allocation.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use ranged_bitmap::Bitty;
    ///
    /// let mut bitmap = Bitty::new();
    /// bitmap.set_range(100, 50); // Automatically grows
    ///
    /// for i in 100..150 {
    ///     assert!(bitmap.get(i));
    /// }
    /// ```
    #[inline]
    pub fn set_range(&mut self, start: usize, len: usize) {
        set_range(&mut self.0, start, len);
    }

    /// Clears all bits in a range to 0.
    ///
    /// For bits beyond current capacity, this operation does nothing.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use ranged_bitmap::Bitty;
    ///
    /// let mut bitmap = Bitty::new();
    ///
    /// bitmap.set_range(0, 100);
    /// bitmap.clear_range(50, 25);
    ///
    /// // Bits 50-74 should be clear, others set
    /// assert!(!bitmap.get(60));
    /// assert!(bitmap.get(40));
    /// assert!(bitmap.get(80));
    /// ```
    #[inline]
    pub fn unset_range(&mut self, start: usize, len: usize) {
        if len == 0 {
            return;
        }

        let capacity = self.capacity();

        // If range starts beyond capacity, do nothing
        if start >= capacity {
            return;
        }

        // If range extends beyond capacity, only clear within capacity
        let actual_len = if start + len > capacity {
            capacity - start
        } else {
            len
        };

        clear_range(&mut self.0, start, actual_len);
    }
}
