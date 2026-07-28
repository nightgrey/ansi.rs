pub mod base;
pub(self) mod array;
pub(self) mod vec;
pub(self) mod smallvec;
pub mod bits;

pub use base::{BitError, Iter, Ranges, calculate_capacity};
pub use array::BitmapArray;
pub use vec::BitmapVec;
pub use smallvec::SmallBitmapVec;

/// Generate a typed [`SmallBitmapVec`] wrapper struct.
///
/// This macro creates a new struct that wraps a `SmallBitMap` with a specific
/// number of bits. The generated struct implements `Deref` and `DerefMut`
/// to provide transparent access to the underlying [`SmallBitmapVec`] methods.
///
/// This is useful for creating type-safe bitmap wrappers with custom inline storage.
///
/// # Syntax
///
/// ```rust
/// use ranged_bitmap::small_bit;
///
/// small_bit!(struct StructName<256>);
/// ```
///
/// # Arguments
///
/// * `struct $name:ident` - The name of the struct to generate
/// * `<$bits:tt>` - The number of bits the bitmap should contain
///
/// # Generated Code
///
/// The macro generates:
/// - A struct wrapping `SmallBitMap<BLOCKS>` where `BLOCKS` is computed from `bits`
/// - A `new()` constructor function
/// - `Deref` and `DerefMut` implementations for transparent method access
///
/// # Example
///
/// ```rust
/// # use crate::small_bitmap;
///
/// small_bitmap!(struct MySmallBitmap<256>);
///
/// let mut bitmap = MySmallBitmap::new();
/// bitmap.set(10);  // Uses Deref to access SmallBitMap methods
/// bitmap.set_range(50, 100);
///
/// assert!(bitmap.get(10));
/// assert!(bitmap.check_range_is_set(50, 100));
/// ```
///
/// # Performance
///
/// The generated wrapper has zero runtime overhead: all method calls
/// are directly forwarded to the underlying `SmallBitMap` through
/// deref coercion, which is optimized away by the compiler.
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


/// Generate a typed bitmap wrapper struct.
///
/// This macro creates a new struct that wraps a `FixedBitMap` with a specific
/// number of bits. The generated struct implements `Deref` and `DerefMut`
/// to provide transparent access to the underlying [`BitmapArray`] methods.
///
/// This is useful for creating type-safe bitmap wrappers with compile-time
/// size guarantees.
///
/// # Syntax
///
/// ```rust
/// use ranged_bitmap::generate_fixed_bit_map_struct;
///
/// generate_fixed_bit_map_struct!(struct StructName<128>);
/// ```
///
/// # Arguments
///
/// * `struct $name:ident` - The name of the struct to generate
/// * `<$bits:tt>` - The number of bits the bitmap should contain
///
/// # Generated Code
///
/// The macro generates:
/// - A struct wrapping `FixedBitMap<BLOCKS>` where `BLOCKS` is computed from `bits`
/// - A `new()` constructor function
/// - `Deref` and `DerefMut` implementations for transparent method access
///
/// # Example
///
/// ```rust
/// use ranged_bitmap::generate_fixed_bit_map_struct;
///
/// generate_fixed_bit_map_struct!(struct MyBitmap<256>);
///
/// let mut bitmap = MyBitmap::new();
/// bitmap.set(10);  // Uses Deref to access FixedBitMap methods
/// bitmap.set_range(50, 100);
///
/// assert!(bitmap.get(10));
/// assert!(bitmap.check_range_is_set(50, 100));
/// ```
///
/// # Performance
///
/// The generated wrapper has zero runtime overhead: all method calls
/// are directly forwarded to the underlying `FixedBitMap` through
/// deref coercion, which is optimized away by the compiler.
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