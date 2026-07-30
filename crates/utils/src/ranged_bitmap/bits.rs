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
use crate::{BitmapArray, BitmapVec, SmallBitmapVec};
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

impl ToOwned for Bits {
    type Owned = BitmapVec;
    #[inline]
    fn to_owned(&self) -> Self::Owned {
        BitmapVec::from(&self.0)
    }
}

impl<T: AsRef<[usize]>> From<&T> for &Bits {
    #[inline]
    fn from(value: &T) -> Self {
        unsafe { &*(value.as_ref() as *const [usize] as *const Self) }
    }
}

impl<T: AsMut<[usize]>> From<&mut T> for &mut Bits {
    #[inline]
    fn from(value: &mut T) -> Self {
        unsafe { &mut *(value.as_mut() as *mut [usize] as *mut Self) }
    }
}

impl From<&BitmapVec> for &Bits {
    #[inline]
    fn from(value: &BitmapVec) -> Self {
        unsafe { &*(value.as_slice() as *const [usize] as *const Self) }
    }
}

impl From<&mut BitmapVec> for &mut Bits {
    #[inline]
    fn from(value: &mut BitmapVec) -> Self {
        unsafe { &mut *(value.as_mut_slice() as *mut [usize] as *mut Self) }
    }
}

impl<const N: usize> From<&BitmapArray<N>> for &Bits {
    #[inline]
    fn from(value: &BitmapArray<N>) -> Self {
        unsafe { &*(value.as_slice() as *const [usize] as *const Self) }
    }
}

impl<const N: usize> From<&mut BitmapArray<N>> for &mut Bits {
    #[inline]
    fn from(value: &mut BitmapArray<N>) -> Self {
        unsafe { &mut *(value.as_mut_slice() as *mut [usize] as *mut Self) }
    }
}

impl<const N: usize> From<&SmallBitmapVec<N>> for &Bits {
    #[inline]
    fn from(value: &SmallBitmapVec<N>) -> Self {
        unsafe { &*(value.as_slice() as *const [usize] as *const Self) }
    }
}

impl<const N: usize> From<&mut SmallBitmapVec<N>> for &mut Bits {
    #[inline]
    fn from(value: &mut SmallBitmapVec<N>) -> Self {
        unsafe { &mut *(value.as_mut_slice() as *mut [usize] as *mut Self) }
    }
}
