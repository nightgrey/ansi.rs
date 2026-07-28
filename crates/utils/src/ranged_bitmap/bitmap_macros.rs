//! The shared method bodies every bitmap container gets.
//!
//! The containers here differ only in how they *store* their blocks, so the
//! operations are written once as macros and pasted into each concrete type.
//! Each macro takes the field holding the blocks — an ident (`data`) or a tuple
//! index (`0`) — and expands to inherent methods.
//!
//! # The vocabulary these macros define
//!
//! Three quantities, three names, never mixed:
//!
//! | method | unit | meaning |
//! |---|---|---|
//! | [`blocks`] | `usize` words | how much storage is allocated |
//! | `capacity` | bits | `blocks() * BITS_IN_USIZE`, always derived, never stored |
//! | `len` | bits | how many bits the container logically holds |
//!
//! # The invariant
//!
//! **Every bit at or past `len` is zero.** It costs nothing to maintain (new
//! blocks are allocated zeroed, and only `truncate` has to clear a tail) and it
//! is what lets `count_ones`, `iter`, `ranges` and `first_set` read the raw
//! blocks without bounds plumbing. `count_zeros` is then exactly
//! `len - count_ones()`.
//!
//! Fixed-size containers satisfy it trivially: their `len` *is* their capacity.
//!
//! # The macros
//!
//! - [`bitmap_read`] — everything immutable. Needs `len()` to exist.
//! - [`bitmap_write`] — mutators that never grow: `unset`, `unset_range`,
//!   `fill`, `clear`.
//! - [`bitmap_fixed`] — `set`/`set_range` for containers that cannot grow;
//!   out of range is a bug and panics.
//! - [`bitmap_grow`] — `set`/`set_range` that extend `len`, plus `reserve`,
//!   `resize` and `truncate`. Needs `reserve_blocks()` and the `len` field.
//!
//! A container defines `len()` itself — one line either way — because that is
//! the single thing that genuinely differs between the fixed and growable
//! flavours.

/// Immutable bitmap operations. See the [module docs](self).
///
/// Expects `len()` and the blocks field to be in scope.
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_read {
    ($blocks:tt) => {
        /// Returns the number of `usize` blocks backing this bitmap.
        #[inline]
        pub fn blocks(&self) -> usize {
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
        pub fn as_blocks(&self) -> &[usize] {
            &self.$blocks
        }

        /// Gets the value of a bit.
        ///
        /// Bits at or past [`len`](Self::len) read as `false`.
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

        /// Iterates exactly `len` bits starting at `start`.
        ///
        /// The range may run past the end of the bitmap: bits at or past
        /// [`len`](Self::len) are clear by the container invariant, and bits
        /// past the allocation read as `false` too, so no clamping is needed.
        #[inline]
        pub fn iter_range(&self, start: usize, len: usize) -> $crate::ranged_bitmap::base::Iter<'_> {
            $crate::ranged_bitmap::base::iter_range(&self.$blocks, start, len)
        }

        /// Iterates the maximal runs of set bits as half-open ranges.
        #[inline]
        pub fn ranges(&self) -> $crate::ranged_bitmap::base::Ranges<'_> {
            $crate::ranged_bitmap::base::ranges(&self.$blocks, self.len())
        }

        /// Checks whether every bit in `start..start + len` is set.
        ///
        /// A range extending past [`len`](Self::len) is never all-set (those
        /// bits are clear by the container invariant). An empty range is
        /// vacuously set.
        #[inline]
        pub fn is_range_set(&self, start: usize, len: usize) -> bool {
            if len == 0 {
                return true;
            }

            if start + len > self.len() {
                return false;
            }

            $crate::ranged_bitmap::base::is_range_set(&self.$blocks, start, len)
        }

        /// Checks whether every bit in `start..start + len` is clear.
        ///
        /// Bits past [`len`](Self::len) count as clear, so a range extending
        /// beyond the end only has to be clear up to `len`.
        #[inline]
        pub fn is_range_unset(&self, start: usize, len: usize) -> bool {
            if len == 0 || start >= self.len() {
                return true;
            }

            let bounded = if start + len > self.len() { self.len() - start } else { len };

            $crate::ranged_bitmap::base::is_range_unset(&self.$blocks, start, bounded)
        }

        /// Finds the first set bit at or after `start`.
        ///
        /// Returns `None` when no bit at or after `start` is set.
        #[inline]
        pub fn first_set(&self, start: usize) -> Option<usize> {
            $crate::ranged_bitmap::base::first_set(&self.$blocks, start, self.len())
        }

        /// Finds the first clear bit at or after `start`.
        ///
        /// Every bit at or past [`len`](Self::len) is clear, so when the bits
        /// that exist are all set this returns the first bit that does not yet
        /// exist — `Some(len())`, or `Some(start)` if `start` is already past
        /// the end. That makes it directly usable as a free-slot search.
        #[inline]
        pub fn first_unset(&self, start: usize) -> Option<usize> {
            if start >= self.len() {
                return Some(start);
            }

            match $crate::ranged_bitmap::base::first_unset(&self.$blocks, start, self.len()) {
                Some(bit) => Some(bit),
                None => Some(self.len()),
            }
        }
    };
}

/// Mutating bitmap operations that never change `len`. See the [module docs](self).
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_write {
    ($blocks:tt) => {
        /// Returns the raw blocks mutably.
        ///
        /// Writing bits at or past [`len`](Self::len) through this breaks the
        /// container invariant; prefer the checked methods.
        #[inline]
        pub fn as_blocks_mut(&mut self) -> &mut [usize] {
            &mut self.$blocks
        }

        /// Sets a bit to 0.
        ///
        /// Bits at or past [`len`](Self::len) are already clear, so this is a
        /// no-op there rather than an error.
        #[inline]
        pub fn unset(&mut self, bit: usize) {
            if bit < self.len() {
                $crate::ranged_bitmap::base::unset(&mut self.$blocks, bit);
            }
        }

        /// Sets every bit in `start..start + len` to 0.
        ///
        /// The range is clamped to [`len`](Self::len); bits beyond it are
        /// already clear.
        #[inline]
        pub fn unset_range(&mut self, start: usize, len: usize) {
            if len == 0 || start >= self.len() {
                return;
            }

            let bounded = if start + len > self.len() { self.len() - start } else { len };

            $crate::ranged_bitmap::base::unset_range(&mut self.$blocks, start, bounded);
        }

        /// Sets every bit currently in the bitmap to 1.
        ///
        /// Does not change [`len`](Self::len).
        #[inline]
        pub fn fill(&mut self) {
            let len = self.len();

            $crate::ranged_bitmap::base::set_range(&mut self.$blocks, 0, len);
        }

        /// Sets every bit currently in the bitmap to 0.
        ///
        /// Does not change [`len`](Self::len) — see `truncate(0)` on growable
        /// bitmaps for that.
        #[inline]
        pub fn clear(&mut self) {
            let len = self.len();

            $crate::ranged_bitmap::base::unset_range(&mut self.$blocks, 0, len);
        }
    };
}

/// `set`/`set_range` for containers that cannot grow. See the [module docs](self).
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_fixed {
    ($blocks:tt) => {
        /// Sets a bit to 1.
        ///
        /// # Panics
        ///
        /// If `bit` is at or past [`len`](Self::len). This bitmap has a fixed
        /// size, so that is a caller bug rather than a request to grow; use
        /// [`try_set`](Self::try_set) to handle it.
        #[inline]
        pub fn set(&mut self, bit: usize) {
            assert!(bit < self.len(), "bit {bit} is out of bounds for a bitmap of {} bits", self.len());

            $crate::ranged_bitmap::base::set(&mut self.$blocks, bit);
        }

        /// Sets a bit to 1, reporting out-of-bounds instead of panicking.
        #[inline]
        pub fn try_set(&mut self, bit: usize) -> Result<(), $crate::ranged_bitmap::base::BitError> {
            if bit >= self.len() {
                return Err($crate::ranged_bitmap::base::BitError::OutOfBounds);
            }

            $crate::ranged_bitmap::base::set(&mut self.$blocks, bit);

            Ok(())
        }

        /// Sets every bit in `start..start + len` to 1.
        ///
        /// # Panics
        ///
        /// If the range extends past [`len`](Self::len).
        #[inline]
        pub fn set_range(&mut self, start: usize, len: usize) {
            if len == 0 {
                return;
            }

            assert!(
                start + len <= self.len(),
                "range {start}..{} is out of bounds for a bitmap of {} bits",
                start + len,
                self.len(),
            );

            $crate::ranged_bitmap::base::set_range(&mut self.$blocks, start, len);
        }

        /// Sets every bit in a range to 1, reporting out-of-bounds instead of panicking.
        #[inline]
        pub fn try_set_range(
            &mut self,
            start: usize,
            len: usize,
        ) -> Result<(), $crate::ranged_bitmap::base::BitError> {
            if len == 0 {
                return Ok(());
            }

            if start + len > self.len() {
                return Err($crate::ranged_bitmap::base::BitError::OutOfBounds);
            }

            $crate::ranged_bitmap::base::set_range(&mut self.$blocks, start, len);

            Ok(())
        }
    };
}

/// `set`/`set_range` that grow, plus capacity management. See the [module docs](self).
///
/// Expects `reserve_blocks(&mut self, blocks: usize)` to exist and the `len`
/// field to be named `len`.
#[macro_export]
#[doc(hidden)]
macro_rules! bitmap_grow {
    ($blocks:tt) => {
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
            $crate::ranged_bitmap::base::unset_range(&mut self.$blocks, len, self.len - len);

            self.len = len;
        }

        /// Sets a bit to 1, growing the bitmap if the bit is past the end.
        #[inline]
        pub fn set(&mut self, bit: usize) {
            if bit >= self.len {
                self.reserve(bit + 1);
                self.len = bit + 1;
            }

            $crate::ranged_bitmap::base::set(&mut self.$blocks, bit);
        }

        /// Sets every bit in `start..start + len` to 1, growing if needed.
        #[inline]
        pub fn set_range(&mut self, start: usize, len: usize) {
            if len == 0 {
                return;
            }

            let end = start + len;

            if end > self.len {
                self.reserve(end);
                self.len = end;
            }

            $crate::ranged_bitmap::base::set_range(&mut self.$blocks, start, len);
        }

        /// Appends a bit to the end of the bitmap.
        #[inline]
        pub fn push(&mut self, value: bool) {
            let bit = self.len;

            self.reserve(bit + 1);
            self.len = bit + 1;

            if value {
                $crate::ranged_bitmap::base::set(&mut self.$blocks, bit);
            }
        }

        /// Removes and returns the last bit, or `None` if the bitmap is empty.
        #[inline]
        pub fn pop(&mut self) -> Option<bool> {
            if self.len == 0 {
                return None;
            }

            let bit = self.len - 1;
            let value = $crate::ranged_bitmap::base::get(&self.$blocks, bit);

            // Clear as we shrink, so the invariant holds for the next `push`.
            $crate::ranged_bitmap::base::unset(&mut self.$blocks, bit);
            self.len = bit;

            Some(value)
        }
    };
}
