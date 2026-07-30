//! Bitmaps with fast range operations, in four storage flavours.
//!
//! | type | storage | grows? |
//! |---|---|---|
//! | [`BitmapArray<N>`] | inline `[usize; N]` | no |
//! | [`BitmapVec`] | boxed slice | yes |
//! | [`SmallBitmapVec<N>`] | `N` blocks inline, then heap | yes |
//! | [`Bits`] / [`BitsMut`] | borrowed `[usize]` | no |
//!
//! All four share one vocabulary, defined once in [`r#impl`]:
//!
//! - `len()` — the number of **bits** the bitmap logically holds
//! - `capacity()` — the number of **bits** addressable without reallocating,
//!   always `blocks() * usize::BITS`
//! - `blocks()` — the number of `usize` **words** allocated
//!
//! and one invariant: **every bit at or past `len` is zero**. For the fixed
//! flavours `len == capacity`, so it holds trivially.
//!
//! [`base`] holds the free functions the containers are built from; they all
//! take bit indices and bit lengths.

#[macro_use]
pub mod r#impl;

pub mod base;
pub mod bits;
pub mod bit_index;
mod array;
mod smallvec;
mod vec;

pub use base::{calculate_bits, calculate_capacity, BitError, Iter, Ones, Ranges, Zeros};
pub use bit_index::BitIndex;
pub use array::BitmapArray;
pub use bits::{Bits, BitsMut};
pub use smallvec::SmallBitmapVec;
pub use vec::BitmapVec;

#[cfg(test)]
mod tests;

/// Generate a named [`SmallBitmapVec`] wrapper sized in **bits**.
///
/// The generated struct derives `Deref`/`DerefMut` to the inner bitmap, so all
/// its methods are available directly. Use this rather than naming
/// `SmallBitmapVec<N>` by hand: `N` is a count of *blocks*, and this macro does
/// the bits-to-blocks conversion for you.
///
/// # Syntax
///
/// `small_bitmap!(Name<BITS>)`, optionally preceded by attributes and a
/// visibility — `small_bitmap!(pub Name<256>)`.
///
/// # Generated code
///
/// - A tuple struct wrapping `SmallBitmapVec<BLOCKS>`, where `BLOCKS` is
///   [`calculate_capacity(BITS)`](calculate_capacity)
/// - A `const fn new()` constructor
/// - `Deref`/`DerefMut` to the inner bitmap
///
/// Note the wrapper sizes the *inline storage*, not the bitmap: like any
/// [`SmallBitmapVec`] it still starts empty and grows on demand, spilling to
/// the heap past `BITS`.
///
/// # Example
///
/// ```rust
/// use utils::small_bitmap;
///
/// small_bitmap!(MySmallBitmap<256>);
///
/// let mut bitmap = MySmallBitmap::new();
///
/// bitmap.set(10);  // Deref reaches SmallBitmapVec's methods
/// bitmap.set(50..150);
///
/// assert!(bitmap.get(10));
/// assert!(bitmap.is_set(50..150));
/// assert_eq!(bitmap.count_ones(), 101);
/// ```
///
/// # Performance
///
/// The wrapper has zero runtime overhead: every call forwards through deref
/// coercion, which the compiler optimizes away.
#[macro_export]
macro_rules! small_bitmap {
    (
        $(#[$meta:meta])*
        $vis:vis $name:ident<$bits:tt>
    ) => {
        $(#[$meta])*
        #[derive(derive_more::Deref, derive_more::DerefMut)]
        $vis struct $name(pub $crate::SmallBitmapVec<{ $crate::calculate_capacity($bits) }>);

        impl $name {
            pub const fn new() -> Self {
                Self($crate::SmallBitmapVec::new())
            }
        }
    };
}


/// Generate a named [`BitmapArray`] wrapper sized in **bits**.
///
/// The generated struct derives `Deref`/`DerefMut` to the inner bitmap, so all
/// its methods are available directly. Use this rather than naming
/// `BitmapArray<N>` by hand: `N` is a count of *blocks*, and this macro does
/// the bits-to-blocks conversion for you.
///
/// # Syntax
///
/// `fixed_bitmap!(Name<BITS>)`, optionally preceded by attributes and a
/// visibility — `fixed_bitmap!(pub Name<128>)`.
///
/// # Generated code
///
/// - A tuple struct wrapping `BitmapArray<BLOCKS>`, where `BLOCKS` is
///   [`calculate_capacity(BITS)`](calculate_capacity)
/// - A `const fn new()` constructor
/// - `Deref`/`DerefMut` to the inner bitmap
///
/// Because blocks are whole `usize` words, the bitmap rounds *up*: a
/// `fixed_bitmap!(X<100>)` holds 128 bits, so `len()` is 128, not 100.
///
/// # Example
///
/// ```rust
/// use utils::fixed_bitmap;
///
/// fixed_bitmap!(MyBitmap<256>);
///
/// let mut bitmap = MyBitmap::new();
///
/// bitmap.set(10);  // Deref reaches BitmapArray's methods
/// bitmap.set(50..150);
///
/// assert!(bitmap.get(10));
/// assert!(bitmap.is_set(50..150));
/// assert_eq!(bitmap.len(), 256);
/// assert_eq!(bitmap.count_ones(), 101);
/// ```
///
/// # Performance
///
/// The wrapper has zero runtime overhead: every call forwards through deref
/// coercion, which the compiler optimizes away.
#[macro_export]
macro_rules! fixed_bitmap {
     (
        $(#[$meta:meta])*
        $vis:vis $name:ident<$bits:tt>
    ) => {
        $(#[$meta])*
        #[derive(derive_more::Deref, derive_more::DerefMut)]
        $vis struct $name(pub $crate::BitmapArray<{ $crate::calculate_capacity($bits) }>);

        impl $name {
            pub const fn new() -> Self {
                Self($crate::BitmapArray::new())
            }
        }
    };
}