use core::mem::size_of;
use core::num::Wrapping;
use core::num::{
    NonZeroI128, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI8, NonZeroIsize, NonZeroU128,
    NonZeroU16, NonZeroU32, NonZeroU64, NonZeroU8, NonZeroUsize,
};

/// Provides various conversion traits for numeric types.
///
/// - A value can be represented by the target type when it lies within
/// the range of scalars supported by the target type.
/// - Conversions with possible precision loss or truncation are admitted.
/// - For floats, overflow maps to `INFINITY` or `NEG_INFINITY`.
///
/// # Examples
///
/// ```
/// # use number::*;
///
/// // Negative integer -> unsigned integer fails.
/// let negative_to_unsigned: u32 = N::try_from(-3);
/// assert_eq!(negative_to_unsigned, None);
///
/// // Large integer -> small integer fails.
/// let large_to_small: i32 = N::try_from(1_000_000_000_000_000_000i64);
/// assert_eq!(large_to_small, None);
///
/// // Decimal -> integer truncates.
/// let decimal_to_integer: i32 = N::try_from(3.14159265f32);
/// assert_eq!(decimal_to_integer, Some(3));
///
/// // Large float -> small float saturates.
/// let large_float_to_small_float: f32 = N::try_from(1.04E+17f64);
/// assert_eq!(large_float_to_small_float, Some(f32::INFINITY));
/// ```
pub const trait Conversion: [const] TryIntoNumber + [const] TryFromNumber + [const] TryFromAny
    // + AsNumber<isize> + AsNumber<i8> + AsNumber<i16> + AsNumber<i32> + AsNumber<i64> + AsNumber<i128>
    // + AsNumber<usize> + AsNumber<u8> + AsNumber<u16> + AsNumber<u32> + AsNumber<u64> + AsNumber<u128>
    // + AsNumber<f32> + AsNumber<f64>
    // + AsNumber<Self>
    // where 
    //     isize: AsNumber<Self>,
    //     i8: AsNumber<Self>,
    //     i16: AsNumber<Self>,
    //     i32: AsNumber<Self>,
    //     i64: AsNumber<Self>,
    //     i128: AsNumber<Self>,
    //     usize: AsNumber<Self>,
    //     u8: AsNumber<Self>,
    //     u16: AsNumber<Self>,
    //     u32: AsNumber<Self>,
    //     u64: AsNumber<Self>,
    //     u128: AsNumber<Self>,
{}

/// A trait for converting into a specific numeric type.
///
/// See [`Conversion`] for more details.
pub const trait TryIntoNumber: Sized + Copy {
    /// Tries to convert `self` to an `isize`.
    #[inline]
    fn try_into_isize(self) -> Option<isize> {
        self.try_into_i64().and_then(TryIntoNumber::try_into_isize)
    }

    /// Tries to convert `self` to an `i8`.
    #[inline]
    fn try_into_i8(self) -> Option<i8> {
        self.try_into_i64().and_then(TryIntoNumber::try_into_i8)
    }

    /// Tries to convert `self` to an `i16`.
    #[inline]
    fn try_into_i16(self) -> Option<i16> {
        self.try_into_i64().and_then(TryIntoNumber::try_into_i16)
    }

    /// Tries to convert `self` to an `i32`.
    #[inline]
    fn try_into_i32(self) -> Option<i32> {
        self.try_into_i64().and_then(TryIntoNumber::try_into_i32)
    }

    /// Tries to convert `self` to an `i64`.
    fn try_into_i64(self) -> Option<i64>;

    /// Tries to convert `self` to an `i128`.
    #[inline]
    fn try_into_i128(self) -> Option<i128> {
        self.try_into_i64().map(From::from)
    }

    /// Tries to convert `self` to a `usize`.
    #[inline]
    fn try_into_usize(self) -> Option<usize> {
        self.try_into_u64().and_then(TryIntoNumber::try_into_usize)
    }

    /// Tries to convert `self` to a `u8`.
    #[inline]
    fn try_into_u8(self) -> Option<u8> {
        self.try_into_u64().and_then(TryIntoNumber::try_into_u8)
    }

    /// Tries to convert `self` to a `u16`.
    #[inline]
    fn try_into_u16(self) -> Option<u16> {
        self.try_into_u64().and_then(TryIntoNumber::try_into_u16)
    }

    /// Tries to convert `self` to a `u32`.
    #[inline]
    fn try_into_u32(self) -> Option<u32> {
        self.try_into_u64().and_then(TryIntoNumber::try_into_u32)
    }

    /// Tries to convert `self` to a `u64`.
    fn try_into_u64(self) -> Option<u64>;

    /// Tries to convert `self` to a `u128`.
    #[inline]
    fn try_into_u128(self) -> Option<u128> {
        self.try_into_u64().map(From::from)
    }

    /// Tries to convert `self` to a `f32`.
    #[inline]
    fn try_into_f32(self) -> Option<f32> {
        match self.try_into_i64() {
            Some(i64) => TryIntoNumber::try_into_f32(i64),
            None => None
        }
    }

    /// Converts the value of `self` to an `f64`.
    #[inline]
    fn try_into_f64(self) -> Option<f64> {
        match self.try_into_i64() {
            Some(i64) => TryIntoNumber::try_into_f64(i64),
            None => self.try_into_u64().and_then(TryIntoNumber::try_into_f64),
        }
    }

    /// Performs the conversion of `self` to an `isize`.
    #[inline]
    fn into_isize(self) -> isize {
        Self::try_into_isize(self).expect("Value cannot be represented by isize")
    }
    /// Performs the conversion of `self` to an `i8`.
    #[inline]
    fn into_i8(self) -> i8 {
        Self::try_into_i8(self).expect("Value cannot be represented by i8")
    }
    /// Performs the conversion of `self` to an `i16`.
    #[inline]
    fn into_i16(self) -> i16 {
        Self::try_into_i16(self).expect("Value cannot be represented by i16")
    }

    /// Performs the conversion of `self` to an `i32`.
    #[inline]
    fn into_i32(self) -> i32 {
        Self::try_into_i32(self).expect("Value cannot be represented by i32")
    }

    /// Performs the conversion of `self` to an `i64`.
    #[inline]
    fn into_i64(self) -> i64 {
        Self::try_into_i64(self).expect("Value cannot be represented by i64")
    }

    /// Performs the conversion of `self` to an `i128`.
    #[inline]
    fn into_i128(self) -> i128 {
        Self::try_into_i128(self).expect("Value cannot be represented by i128")
    }

    #[inline]
    fn into_usize(self) -> usize {
        Self::try_into_usize(self).expect("Value cannot be represented by usize")
    }

    #[inline]
    fn into_u8(self) -> u8 {
        Self::try_into_u8(self).expect("Value cannot be represented by u8")
    }

    #[inline]
    fn into_u16(self) -> u16 {
        Self::try_into_u16(self).expect("Value cannot be represented by u16")
    }

    #[inline]
    fn into_u32(self) -> u32 {
        Self::try_into_u32(self).expect("Value cannot be represented by u32")
    }

    #[inline]
    fn into_u64(self) -> u64 {
        Self::try_into_u64(self).expect("Value cannot be represented by u64")
    }

    #[inline]
    fn into_u128(self) -> u128 {
        Self::try_into_u128(self).expect("Value cannot be represented by u128")
    }

    #[inline]
    fn into_f32(self) -> f32 {
        Self::try_into_f32(self).expect("Value cannot be represented by f32")
    }

    /// Performs the conversion of `self` to an `f64`.
    #[inline]
    fn into_f64(self) -> f64 {
        Self::try_into_f64(self).expect("Value cannot be represented by f64")
    }
}

/// A trait for converting from a specific numeric type.
///
/// See [`Conversion`] for more details.
pub const trait TryFromNumber: Sized {
    /// Tries to perform the conversion from an `isize`.
    #[inline]
    fn try_from_isize(n: isize) -> Option<Self> {
        n.try_into_i64().and_then(TryFromNumber::try_from_i64)
    }

    /// Tries to perform the conversion from an `i8`.
    #[inline]
    fn try_from_i8(n: i8) -> Option<Self> {
        TryFromNumber::try_from_i64(From::from(n))
    }

    /// Tries to perform the conversion from an `i16`.
    #[inline]
    fn try_from_i16(n: i16) -> Option<Self> {
        TryFromNumber::try_from_i64(From::from(n))
    }

    /// Tries to perform the conversion from an `i32`.
    #[inline]
    fn try_from_i32(n: i32) -> Option<Self> {
        TryFromNumber::try_from_i64(From::from(n))
    }

    /// Tries to perform the conversion from an `i64`.
    fn try_from_i64(n: i64) -> Option<Self>;

    /// Tries to perform the conversion from an `i128`.
    #[inline]
    fn try_from_i128(n: i128) -> Option<Self> {
        n.try_into_i64().and_then(TryFromNumber::try_from_i64)
    }

    /// Tries to perform the conversion from a `usize`.
    #[inline]
    fn try_from_usize(n: usize) -> Option<Self> {
        n.try_into_u64().and_then(TryFromNumber::try_from_u64)
    }

    /// Tries to perform the conversion from an `u8`.
    #[inline]
    fn try_from_u8(n: u8) -> Option<Self> {
        TryFromNumber::try_from_u64(From::from(n))
    }

    /// Tries to perform the conversion from an `u16`.
    #[inline]
    fn try_from_u16(n: u16) -> Option<Self> {
        TryFromNumber::try_from_u64(From::from(n))
    }

    /// Tries to perform the conversion from an `u32`.
    #[inline]
    fn try_from_u32(n: u32) -> Option<Self> {
        TryFromNumber::try_from_u64(From::from(n))
    }

    /// Tries to perform the conversion from an `u64`.
    fn try_from_u64(n: u64) -> Option<Self>;

    /// Tries to perform the conversion from an `u128`.
    #[inline]
    fn try_from_u128(n: u128) -> Option<Self> {
        n.try_into_u64().and_then(TryFromNumber::try_from_u64)
    }

    /// Tries to perform the conversion from an `f32`.
    #[inline]
    fn try_from_f32(n: f32) -> Option<Self> {
        TryFromNumber::try_from_f64(From::from(n))
    }

    /// Tries to perform the conversion from an `f64`.
    #[inline]
    fn try_from_f64(n: f64) -> Option<Self> {
        match n.try_into_i64() {
            Some(i) => TryFromNumber::try_from_i64(i),
            None => match n.try_into_u64() {
                Some(u) => TryFromNumber::try_from_u64(u),
                None => None,
            },
        }
    }

    /// Performs the conversion from an `isize`.
    #[inline]
    fn from_isize(n: isize) -> Self {
        TryFromNumber::try_from_i64(n as i64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from an `i8`.
    #[inline]
    fn from_i8(n: i8) -> Self {
        TryFromNumber::try_from_i64(n as i64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from an `i16`.
    #[inline]
    fn from_i16(n: i16) -> Self {
        TryFromNumber::try_from_i64(n as i64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from an `i32`.
    #[inline]
    fn from_i32(n: i32) -> Self {
        TryFromNumber::try_from_i64(n as i64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from an `i64`.
    #[inline]
    fn from_i64(n: i64) -> Self {
        TryFromNumber::try_from_i64(n).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from an `i128`.
    #[inline]
    fn from_i128(n: i128) -> Self {
        TryFromNumber::try_from_i128(n).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from a `usize`.
    #[inline]
    fn from_usize(n: usize) -> Self {
        TryFromNumber::try_from_u64(n as u64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from a `u8`.
    #[inline]
    fn from_u8(n: u8) -> Self {
        TryFromNumber::try_from_u64(n as u64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from a `u32`.
    #[inline]
    fn from_u16(n: u16) -> Self {
        TryFromNumber::try_from_u64(n as u64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from a `u32`.
    #[inline]
    fn from_u32(n: u32) -> Self {
        TryFromNumber::try_from_u64(n as u64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from a `u64`.
    #[inline]
    fn from_u64(n: u64) -> Self {
        TryFromNumber::try_from_u64(n).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from a `u128`.
    #[inline]
    fn from_u128(n: u128) -> Self {
        TryFromNumber::try_from_u128(n).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from an `f32`.
    #[inline]
    fn from_f32(n: f32) -> Self {
        TryFromNumber::try_from_f64(n as f64).expect("Value cannot be represented by this type")
    }

    /// Performs the conversion from an `f64`.
    #[inline]
    fn from_f64(n: f64) -> Self {
        TryFromNumber::try_from_f64(n).expect("Value cannot be represented by this type")
    }
}


/// An interface for converting from any numeric type.
pub const trait TryFromAny: Sized + [const] TryIntoNumber {
    /// Tries to perform the conversion.
    fn try_from_any<N: [const] TryIntoNumber>(number: N) -> Option<Self>;

    /// Performs the conversion.
    fn from_any<N: [const] TryIntoNumber>(number: N) -> Self {
        match Self::try_from_any(number) {
            Some(value) => value,
            None => panic!("Value cannot be represented by [`Self`]"),
        }
    }
}

/// A trait for converting between numeric types using the `as` operator.
///
/// - Conversions with possible precision loss or truncation are admitted.
/// - The conversions must never fail.
///
/// # Examples
///
/// ```
/// # use number::AsNumber;
/// let three: i32 = (3.14159265f32).as_();
/// assert_eq!(three, 3);
/// ```
pub const trait AsNumber<T>: 'static + Copy
where
    T: 'static + Copy,
{
    /// Performs the conversion using `as`.
    fn as_(self) -> T;
}


// TryIntoNumber

macro_rules! impl_try_into_number_int_to_int {
    ($SrcT:ident : $( fn $method:ident -> $DstT:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$DstT> {
            let min = $DstT::MIN as $SrcT;
            let max = $DstT::MAX as $SrcT;
            if size_of::<$SrcT>() <= size_of::<$DstT>() || (min <= self && self <= max) {
                Some(self as $DstT)
            } else {
                None
            }
        }
    )*}
}

macro_rules! impl_try_into_number_int_to_uint {
    ($SrcT:ident : $( fn $method:ident -> $DstT:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$DstT> {
            let max = $DstT::MAX as $SrcT;
            if 0 <= self && (size_of::<$SrcT>() <= size_of::<$DstT>() || self <= max) {
                Some(self as $DstT)
            } else {
                None
            }
        }
    )*}
}

macro_rules! impl_try_into_number_int {
    ($T:ident) => {
        const impl TryIntoNumber for $T {
            impl_try_into_number_int_to_int! { $T:
                fn try_into_isize -> isize;
                fn try_into_i8 -> i8;
                fn try_into_i16 -> i16;
                fn try_into_i32 -> i32;
                fn try_into_i64 -> i64;
                fn try_into_i128 -> i128;
            }

            impl_try_into_number_int_to_uint! { $T:
                fn try_into_usize -> usize;
                fn try_into_u8 -> u8;
                fn try_into_u16 -> u16;
                fn try_into_u32 -> u32;
                fn try_into_u64 -> u64;
                fn try_into_u128 -> u128;
            }

            #[inline]
            fn try_into_f32(self) -> Option<f32> {
                Some(self as f32)
            }
            #[inline]
            fn try_into_f64(self) -> Option<f64> {
                Some(self as f64)
            }
        }
    };
}

impl_try_into_number_int!(isize);
impl_try_into_number_int!(i8);
impl_try_into_number_int!(i16);
impl_try_into_number_int!(i32);
impl_try_into_number_int!(i64);
impl_try_into_number_int!(i128);

macro_rules! impl_try_into_number_uint_to_int {
    ($SrcT:ident : $( fn $method:ident -> $DstT:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$DstT> {
            let max = $DstT::MAX as $SrcT;
            if size_of::<$SrcT>() < size_of::<$DstT>() || self <= max {
                Some(self as $DstT)
            } else {
                None
            }
        }
    )*}
}

macro_rules! impl_try_into_number_uint_to_uint {
    ($SrcT:ident : $( fn $method:ident -> $DstT:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$DstT> {
            let max = $DstT::MAX as $SrcT;
            if size_of::<$SrcT>() <= size_of::<$DstT>() || self <= max {
                Some(self as $DstT)
            } else {
                None
            }
        }
    )*}
}

macro_rules! impl_try_into_number_uint {
    ($T:ident) => {
        const impl TryIntoNumber for $T {
            impl_try_into_number_uint_to_int! { $T:
                fn try_into_isize -> isize;
                fn try_into_i8 -> i8;
                fn try_into_i16 -> i16;
                fn try_into_i32 -> i32;
                fn try_into_i64 -> i64;
                fn try_into_i128 -> i128;
            }

            impl_try_into_number_uint_to_uint! { $T:
                fn try_into_usize -> usize;
                fn try_into_u8 -> u8;
                fn try_into_u16 -> u16;
                fn try_into_u32 -> u32;
                fn try_into_u64 -> u64;
                fn try_into_u128 -> u128;
            }

            #[inline]
            fn try_into_f32(self) -> Option<f32> {
                Some(self as f32)
            }
            #[inline]
            fn try_into_f64(self) -> Option<f64> {
                Some(self as f64)
            }
        }
    };
}

impl_try_into_number_uint!(usize);
impl_try_into_number_uint!(u8);
impl_try_into_number_uint!(u16);
impl_try_into_number_uint!(u32);
impl_try_into_number_uint!(u64);
impl_try_into_number_uint!(u128);

macro_rules! impl_try_into_number_nonzero_to_method {
    ($SrcT:ident : $( fn $method:ident -> $DstT:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$DstT> {
            self.get().$method()
        }
    )*}
}

macro_rules! impl_try_into_number_nonzero {
    ($T:ident) => {
        const impl TryIntoNumber for $T {
            impl_try_into_number_nonzero_to_method! { $T:
                fn try_into_isize -> isize;
                fn try_into_i8 -> i8;
                fn try_into_i16 -> i16;
                fn try_into_i32 -> i32;
                fn try_into_i64 -> i64;
                fn try_into_i128 -> i128;

                fn try_into_usize -> usize;
                fn try_into_u8 -> u8;
                fn try_into_u16 -> u16;
                fn try_into_u32 -> u32;
                fn try_into_u64 -> u64;
                fn try_into_u128 -> u128;

                fn try_into_f32 -> f32;
                fn try_into_f64 -> f64;
            }
        }
    };
}

impl_try_into_number_nonzero!(NonZeroUsize);
impl_try_into_number_nonzero!(NonZeroU8);
impl_try_into_number_nonzero!(NonZeroU16);
impl_try_into_number_nonzero!(NonZeroU32);
impl_try_into_number_nonzero!(NonZeroU64);
impl_try_into_number_nonzero!(NonZeroU128);

impl_try_into_number_nonzero!(NonZeroIsize);
impl_try_into_number_nonzero!(NonZeroI8);
impl_try_into_number_nonzero!(NonZeroI16);
impl_try_into_number_nonzero!(NonZeroI32);
impl_try_into_number_nonzero!(NonZeroI64);
impl_try_into_number_nonzero!(NonZeroI128);

macro_rules! impl_try_into_number_float_to_float {
    ($SrcT:ident : $( fn $method:ident -> $DstT:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$DstT> {
            // We can safely cast all values, whether NaN, +-inf, or finite.
            // Finite values that are reducing size may saturate to +-inf.
            Some(self as $DstT)
        }
    )*}
}

macro_rules! float_to_int_unchecked {
    // SAFETY: Must not be NaN or infinite; must be representable as the integer after truncating.
    // We already checked that the float is in the exclusive range `(MIN-1, MAX+1)`.
    ($float:expr => $int:ty) => {
        unsafe { $float as $int }
    };
}

macro_rules! impl_try_into_number_float_to_signed_int {
    ($f:ident : $( fn $method:ident -> $i:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$i> {
            // Float as int truncates toward zero, so we want to allow values
            // in the exclusive range `(MIN-1, MAX+1)`.
            if size_of::<$f>() > size_of::<$i>() {
                // With a larger size, we can represent the range exactly.
                const MIN_M1: $f = $i::MIN as $f - 1.0;
                const MAX_P1: $f = $i::MAX as $f + 1.0;
                if self > MIN_M1 && self < MAX_P1 {
                    return Some(float_to_int_unchecked!(self => $i));
                }
            } else {
                // We can't represent `MIN-1` exactly, but there's no fractional part
                // at this magnitude, so we can just use a `MIN` inclusive boundary.
                const MIN: $f = $i::MIN as $f;
                // We can't represent `MAX` exactly, but it will round up to exactly
                // `MAX+1` (a power of two) when we cast it.
                const MAX_P1: $f = $i::MAX as $f;
                if self >= MIN && self < MAX_P1 {
                    return Some(float_to_int_unchecked!(self => $i));
                }
            }
            None
        }
    )*}
}

macro_rules! impl_try_into_number_float_to_unsigned_int {
    ($f:ident : $( fn $method:ident -> $u:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$u> {
            // Float as int truncates toward zero, so we want to allow values
            // in the exclusive range `(-1, MAX+1)`.
            if size_of::<$f>() > size_of::<$u>() {
                // With a larger size, we can represent the range exactly.
                const MAX_P1: $f = $u::MAX as $f + 1.0;
                if self > -1.0 && self < MAX_P1 {
                    return Some(float_to_int_unchecked!(self => $u));
                }
            } else {
                // We can't represent `MAX` exactly, but it will round up to exactly
                // `MAX+1` (a power of two) when we cast it.
                // (`u128::MAX as f32` is infinity, but this is still ok.)
                const MAX_P1: $f = $u::MAX as $f;
                if self > -1.0 && self < MAX_P1 {
                    return Some(float_to_int_unchecked!(self => $u));
                }
            }
            None
        }
    )*}
}

macro_rules! impl_try_into_number_float {
    ($T:ident) => {
        const impl TryIntoNumber for $T {
            impl_try_into_number_float_to_signed_int! { $T:
                fn try_into_isize -> isize;
                fn try_into_i8 -> i8;
                fn try_into_i16 -> i16;
                fn try_into_i32 -> i32;
                fn try_into_i64 -> i64;
                fn try_into_i128 -> i128;
            }

            impl_try_into_number_float_to_unsigned_int! { $T:
                fn try_into_usize -> usize;
                fn try_into_u8 -> u8;
                fn try_into_u16 -> u16;
                fn try_into_u32 -> u32;
                fn try_into_u64 -> u64;
                fn try_into_u128 -> u128;
            }

            impl_try_into_number_float_to_float! { $T:
                fn try_into_f32 -> f32;
                fn try_into_f64 -> f64;
            }
        }
    };
}

impl_try_into_number_float!(f32);
impl_try_into_number_float!(f64);

// TryFromNumber

macro_rules! impl_try_from_number {
    ($T:ty, $to_ty:ident) => {
        const impl TryFromNumber for $T {
            #[inline]
            fn try_from_isize(n: isize) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_i8(n: i8) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_i16(n: i16) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_i32(n: i32) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_i64(n: i64) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_i128(n: i128) -> Option<$T> {
                n.$to_ty()
            }

            #[inline]
            fn try_from_usize(n: usize) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_u8(n: u8) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_u16(n: u16) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_u32(n: u32) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_u64(n: u64) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_u128(n: u128) -> Option<$T> {
                n.$to_ty()
            }

            #[inline]
            fn try_from_f32(n: f32) -> Option<$T> {
                n.$to_ty()
            }
            #[inline]
            fn try_from_f64(n: f64) -> Option<$T> {
                n.$to_ty()
            }
        }
    };
}

impl_try_from_number!(isize, try_into_isize);
impl_try_from_number!(i8, try_into_i8);
impl_try_from_number!(i16, try_into_i16);
impl_try_from_number!(i32, try_into_i32);
impl_try_from_number!(i64, try_into_i64);
impl_try_from_number!(i128, try_into_i128);
impl_try_from_number!(usize, try_into_usize);
impl_try_from_number!(u8, try_into_u8);
impl_try_from_number!(u16, try_into_u16);
impl_try_from_number!(u32, try_into_u32);
impl_try_from_number!(u64, try_into_u64);
impl_try_from_number!(u128, try_into_u128);
impl_try_from_number!(f32, try_into_f32);
impl_try_from_number!(f64, try_into_f64);

macro_rules! impl_try_from_number_nonzero {
    ($T:ty, $to_ty:ident) => {
        const impl TryFromNumber for $T {
            #[inline]
            fn try_from_isize(n: isize) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_i8(n: i8) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_i16(n: i16) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_i32(n: i32) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_i64(n: i64) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_i128(n: i128) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }

            #[inline]
            fn try_from_usize(n: usize) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_u8(n: u8) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_u16(n: u16) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_u32(n: u32) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_u64(n: u64) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_u128(n: u128) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }

            #[inline]
            fn try_from_f32(n: f32) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
            #[inline]
            fn try_from_f64(n: f64) -> Option<$T> {
                n.$to_ty().and_then(Self::new)
            }
        }
    };
}

impl_try_from_number_nonzero!(NonZeroIsize, try_into_isize);
impl_try_from_number_nonzero!(NonZeroI8, try_into_i8);
impl_try_from_number_nonzero!(NonZeroI16, try_into_i16);
impl_try_from_number_nonzero!(NonZeroI32, try_into_i32);
impl_try_from_number_nonzero!(NonZeroI64, try_into_i64);
impl_try_from_number_nonzero!(NonZeroI128, try_into_i128);
impl_try_from_number_nonzero!(NonZeroUsize, try_into_usize);
impl_try_from_number_nonzero!(NonZeroU8, try_into_u8);
impl_try_from_number_nonzero!(NonZeroU16, try_into_u16);
impl_try_from_number_nonzero!(NonZeroU32, try_into_u32);
impl_try_from_number_nonzero!(NonZeroU64, try_into_u64);
impl_try_from_number_nonzero!(NonZeroU128, try_into_u128);

macro_rules! impl_try_into_number_wrapping {
    ($( fn $method:ident -> $i:ident ; )*) => {$(
        #[inline]
        fn $method(self) -> Option<$i> {
            (self.0).$method()
        }
    )*}
}

const impl<T: [const] TryIntoNumber> TryIntoNumber for Wrapping<T> {
    impl_try_into_number_wrapping! {
        fn try_into_isize -> isize;
        fn try_into_i8 -> i8;
        fn try_into_i16 -> i16;
        fn try_into_i32 -> i32;
        fn try_into_i64 -> i64;
        fn try_into_i128 -> i128;

        fn try_into_usize -> usize;
        fn try_into_u8 -> u8;
        fn try_into_u16 -> u16;
        fn try_into_u32 -> u32;
        fn try_into_u64 -> u64;
        fn try_into_u128 -> u128;

        fn try_into_f32 -> f32;
        fn try_into_f64 -> f64;
    }
}

macro_rules! impl_try_from_number_wrapping {
    ($( fn $method:ident ( $i:ident ); )*) => {$(
        #[inline]
        fn $method(n: $i) -> Option<Self> {
            T::$method(n).map(Wrapping)
        }
    )*}
}

impl<T: TryFromNumber> TryFromNumber for Wrapping<T> {
    impl_try_from_number_wrapping! {
        fn try_from_isize(isize);
        fn try_from_i8(i8);
        fn try_from_i16(i16);
        fn try_from_i32(i32);
        fn try_from_i64(i64);
        fn try_from_i128(i128);

        fn try_from_usize(usize);
        fn try_from_u8(u8);
        fn try_from_u16(u16);
        fn try_from_u32(u32);
        fn try_from_u64(u64);
        fn try_from_u128(u128);

        fn try_from_f32(f32);
        fn try_from_f64(f64);
    }
}

// TryFrom

macro_rules! impl_try_from {
    ($T:ty, $conv:ident) => {
        const impl TryFromAny for $T {
            #[inline]
            fn try_from_any<N: [const] TryIntoNumber>(number: N) -> Option<$T> {
                number.$conv()
            }
        }
    };
}

impl_try_from!(u8, try_into_u8);
impl_try_from!(u16, try_into_u16);
impl_try_from!(u32, try_into_u32);
impl_try_from!(u64, try_into_u64);
impl_try_from!(u128, try_into_u128);
impl_try_from!(usize, try_into_usize);
impl_try_from!(i8, try_into_i8);
impl_try_from!(i16, try_into_i16);
impl_try_from!(i32, try_into_i32);
impl_try_from!(i64, try_into_i64);
impl_try_from!(i128, try_into_i128);
impl_try_from!(isize, try_into_isize);
impl_try_from!(f32, try_into_f32);
impl_try_from!(f64, try_into_f64);

macro_rules! impl_try_from_nonzero {
    ($T:ty, $conv:ident) => {
        const impl TryFromAny for $T {
            #[inline]
            fn try_from_any<N: [const] TryIntoNumber>(number: N) -> Option<$T> {
                match number.$conv() {
                    Some(value) => Self::new(value),
                    None => None,
                }
            }
        }
    };
}

impl_try_from_nonzero!(NonZeroUsize, try_into_usize);
impl_try_from_nonzero!(NonZeroU8, try_into_u8);
impl_try_from_nonzero!(NonZeroU16, try_into_u16);
impl_try_from_nonzero!(NonZeroU32, try_into_u32);
impl_try_from_nonzero!(NonZeroU64, try_into_u64);
impl_try_from_nonzero!(NonZeroU128, try_into_u128);

impl_try_from_nonzero!(NonZeroIsize, try_into_isize);
impl_try_from_nonzero!(NonZeroI8, try_into_i8);
impl_try_from_nonzero!(NonZeroI16, try_into_i16);
impl_try_from_nonzero!(NonZeroI32, try_into_i32);
impl_try_from_nonzero!(NonZeroI64, try_into_i64);
impl_try_from_nonzero!(NonZeroI128, try_into_i128);

const impl<T: [const] TryFromAny> TryFromAny for Wrapping<T> {
    fn try_from_any<N: [const] TryIntoNumber>(number: N) -> Option<Self> {
        T::try_from_any(number).map(Wrapping)
    }
}

// AsNumber

macro_rules! impl_as_number {
    (@ $T: ty =>  impl $U: ty ) => {
        const impl AsNumber<$U> for $T {
            #[inline] fn as_(self) -> $U { self as $U }
        }
    };
    (@ $T: ty => { $( $U: ty ),* } ) => {$(
        impl_as_number!(@ $T => impl $U);
    )*};
    ($T: ty => { $( $U: ty ),* } ) => {
        impl_as_number!(@ $T => { $( $U ),* });
        impl_as_number!(@ $T => { u8, u16, u32, u64, u128, usize });
        impl_as_number!(@ $T => { i8, i16, i32, i64, i128, isize });
    };
}

impl_as_number!(u8 => { char, f32, f64 });
impl_as_number!(i8 => { f32, f64 });
impl_as_number!(u16 => { f32, f64 });
impl_as_number!(i16 => { f32, f64 });
impl_as_number!(u32 => { f32, f64 });
impl_as_number!(i32 => { f32, f64 });
impl_as_number!(u64 => { f32, f64 });
impl_as_number!(i64 => { f32, f64 });
impl_as_number!(u128 => { f32, f64 });
impl_as_number!(i128 => { f32, f64 });
impl_as_number!(usize => { f32, f64 });
impl_as_number!(isize => { f32, f64 });
impl_as_number!(f32 => { f32, f64 });
impl_as_number!(f64 => { f32, f64 });
impl_as_number!(char => { char });
impl_as_number!(bool => {});


const impl Conversion for i8 {}
const impl Conversion for i16 {}
const impl Conversion for i32 {}
const impl Conversion for i64 {}
const impl Conversion for i128 {}
const impl Conversion for isize {}
const impl Conversion for u8 {}
const impl Conversion for u16 {}
const impl Conversion for u32 {}
const impl Conversion for u64 {}
const impl Conversion for u128 {}
const impl Conversion for usize {}
const impl Conversion for f32 {}
const impl Conversion for f64 {}
