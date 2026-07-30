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

use std::borrow::{Borrow, BorrowMut};
use std::ops::{Deref, DerefMut};

use super::base::calculate_bits;

/// An immutable bitmap view over a slice of blocks.
///
/// Every bit in the underlying slice exists, so `len() == capacity()`.
#[repr(transparent)]
pub struct Bits(pub [usize]);

impl Bits {
    #[inline]
    pub const fn new<B: ?Sized + [const] AsRef<[usize]>>(slice: &B) -> &Self {
        unsafe { &*(slice.as_ref() as *const [usize] as *const Self) }
    }

    #[inline]
    pub const fn new_mut<B: ?Sized + [const] AsMut<[usize]>>(slice: &mut B) -> &mut Self {
        unsafe { &mut *(slice.as_mut() as *mut [usize] as *mut Self) }
    }
    
    pub const fn len(&self) -> usize {
        self.capacity()
    }

    crate::bitmap_read!(0);
    crate::bitmap_write_common!(0);
    crate::bitmap_write_fixed!(0);
}

const impl From<&mut [usize]> for &mut Bits {
    #[inline]
    fn from(value: &mut [usize]) -> Self {
        unsafe { std::mem::transmute(value) }
    }
}


const impl From<&[usize]> for &Bits {
    #[inline]
    fn from(value: &[usize]) -> Self {
        unsafe { std::mem::transmute(value) }
    }
}

const impl Deref for Bits {
    type Target = [usize];

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

const impl DerefMut for Bits {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}


const impl AsRef<[usize]> for Bits {
    #[inline]
    fn as_ref(&self) -> &[usize] {
        &self.0
    }
}

const impl AsMut<[usize]> for Bits {
    #[inline]
    fn as_mut(&mut self) -> &mut [usize] {
        &mut self.0
    }
}


const impl Borrow<[usize]> for Bits {
    #[inline]
    fn borrow(&self) -> &[usize] {
        &self.0
    }
}

const impl BorrowMut<[usize]> for Bits {
    #[inline]
    fn borrow_mut(&mut self) -> &mut [usize] {
        &mut self.0
    }
}
