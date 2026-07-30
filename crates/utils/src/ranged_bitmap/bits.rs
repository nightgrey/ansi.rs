//! Borrowed bitmap views over a `[usize]` slice.
//!
//! [`Bits`] and [`BitsMut`] are `repr(transparent)` wrappers that let any
//! existing block slice be treated as a bitmap without copying. Like
//! [`BitmapArray`](super::BitmapArray) they are fixed-size: their
//! [`len`](Bits::len) *is* their capacity, so every bit they name exists.
//!
//! See the [macros module](super::r#impl) for the vocabulary all the bitmaps
//! share.
//!
//! # Examples
//!
//! ```rust
//! use utils::ranged_bitmap::bits::{Bits, BitsMut};
//!
//! let mut blocks = [0usize; 2];
//!
//! BitsMut::new(&mut blocks).set(10..15);
//!
//! let view = Bits::new(&blocks);
//!
//! assert_eq!(view.len(), 2 * usize::BITS as usize);
//! assert_eq!(view.count_ones(), 5);
//! assert_eq!(view.ranges().collect::<Vec<_>>(), vec![10..15]);
//! ```

use derive_more::{AsMut, AsRef, Deref, DerefMut};

use super::base::calculate_bits;

/// An immutable bitmap view over a slice of blocks.
///
/// Every bit in the underlying slice exists, so `len() == capacity()`.
#[derive(Deref, AsRef, AsMut)]
#[as_ref(forward)]
#[as_mut(forward)]
#[repr(transparent)]
pub struct Bits(pub [usize]);

impl Bits {
    /// Wraps a block slice as a bitmap view.
    #[inline]
    pub const fn new(blocks: &[usize]) -> &Self {
        // SAFETY: `Bits` is `repr(transparent)` over `[usize]`.
        unsafe { &*(blocks as *const [usize] as *const Self) }
    }

    /// Returns the number of bits in the view.
    ///
    /// Always `blocks() * usize::BITS`.
    #[inline]
    pub const fn len(&self) -> usize {
        calculate_bits(self.0.len())
    }

    crate::bitmap_read!(0);
}

/// A mutable bitmap view over a slice of blocks.
///
/// Every bit in the underlying slice exists, so `len() == capacity()` and
/// setting a bit out of range panics rather than growing.
#[derive(Deref, DerefMut, AsRef, AsMut)]
#[as_ref(forward)]
#[as_mut(forward)]
#[repr(transparent)]
pub struct BitsMut(pub [usize]);

impl BitsMut {
    /// Wraps a mutable block slice as a bitmap view.
    #[inline]
    pub const fn new(blocks: &mut [usize]) -> &mut Self {
        // SAFETY: `BitsMut` is `repr(transparent)` over `[usize]`.
        unsafe { &mut *(blocks as *mut [usize] as *mut Self) }
    }

    /// Reborrows as an immutable view.
    #[inline]
    pub const fn as_bits(&self) -> &Bits {
        Bits::new(&self.0)
    }

    /// Returns the number of bits in the view.
    ///
    /// Always `blocks() * usize::BITS`.
    #[inline]
    pub const fn len(&self) -> usize {
        calculate_bits(self.0.len())
    }

    crate::bitmap_read!(0);
    crate::bitmap_write_common!(0);
    crate::bitmap_write_fixed!(0);
}
