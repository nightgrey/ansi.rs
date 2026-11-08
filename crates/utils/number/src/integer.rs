use super::ops::{BitOps, ConditionalOps, WrappingOps};
use crate::number::Number;
use crate::{SaturatingSigned, SaturatingUnsigned};
use std::num::ParseIntError;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Shl, Shr};
use std::ops::{Neg, Not};

pub const trait Integer:
    [const] Number
    + [const] Eq
    + [const] Ord
    + [const] Not<Output = Self>
    + [const] BitAnd<Output = Self>
    + [const] BitAndAssign
    + [const] BitOr<Output = Self>
    + [const] BitOrAssign
    + [const] BitXor<Output = Self>
    + [const] BitXorAssign
    + [const] Shl<usize, Output = Self>
    + [const] Shr<usize, Output = Self>
    + [const] ConditionalOps
    + [const] WrappingOps
{
    /// Convert from a string and radix (typically `2..=36`).
    ///
    /// # Examples
    ///
    /// ```rust
    /// use number::Integer;
    ///
    /// let result = <i32 as Integer>::from_str_radix("27", 10);
    /// assert_eq!(result, Ok(27));
    ///
    /// let result = <i32 as Integer>::from_str_radix("foo", 10);
    /// assert!(result.is_err());
    /// ```
    ///
    /// # Supported radices
    ///
    /// The exact range of supported radices is at the discretion of each type implementation. For
    /// primitive integers, this is implemented by the inherent `from_str_radix` methods in the
    /// standard library, which **panic** if the radix is not in the range from 2 to 36. The
    /// implementation in this crate for primitive floats is similar.
    ///
    /// For third-party types, it is suggested that implementations should follow suit and at least
    /// accept `2..=36` without panicking, but an `Err` may be returned for any unsupported radix.
    /// It's possible that a type might not even support the common radix 10, nor any, if string
    /// parsing doesn't make sense for that type.
    fn from_str_radix(src: &str, radix: u32) -> Result<Self, ParseIntError>;

    /// Returns the number of ones in the binary representation of `self`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0b01001100u8;
    ///
    /// assert_eq!(n.count_ones(), 3);
    /// ```
    fn count_ones(self) -> u32;

    /// Returns the number of zeros in the binary representation of `self`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0b01001100u8;
    ///
    /// assert_eq!(n.count_zeros(), 5);
    /// ```
    fn count_zeros(self) -> u32;

    /// Returns the number of leading ones in the binary representation
    /// of `self`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0xF00Du16;
    ///
    /// assert_eq!(n.leading_ones(), 4);
    /// ```
    fn leading_ones(self) -> u32 {
        (!self).leading_zeros()
    }

    /// Returns the number of leading zeros in the binary representation
    /// of `self`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0b0101000u16;
    ///
    /// assert_eq!(n.leading_zeros(), 10);
    /// ```
    fn leading_zeros(self) -> u32;

    /// Returns the number of trailing ones in the binary representation
    /// of `self`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0xBEEFu16;
    ///
    /// assert_eq!(n.trailing_ones(), 4);
    /// ```
    fn trailing_ones(self) -> u32 {
        (!self).trailing_zeros()
    }

    /// Returns the number of trailing zeros in the binary representation
    /// of `self`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0b0101000u16;
    ///
    /// assert_eq!(n.trailing_zeros(), 3);
    /// ```
    fn trailing_zeros(self) -> u32;

    /// Shifts the bits to the left by a specified amount, `n`, wrapping
    /// the truncated bits to the end of the resulting integer.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    /// let m = 0x3456789ABCDEF012u64;
    ///
    /// assert_eq!(n.rotate_left(12), m);
    /// ```

    #[must_use]
    fn rotate_left(self, n: u32) -> Self;

    /// Shifts the bits to the right by a specified amount, `n`, wrapping
    /// the truncated bits to the beginning of the resulting integer.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    /// let m = 0xDEF0123456789ABCu64;
    ///
    /// assert_eq!(n.rotate_right(12), m);
    /// ```
    #[must_use]
    fn rotate_right(self, n: u32) -> Self;

    /// Shifts the bits to the left by a specified amount, `n`, filling
    /// zeros in the least significant bits.
    ///
    /// This is bitwise equivalent to signed `Shl`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    /// let m = 0x3456789ABCDEF000u64;
    ///
    /// assert_eq!(n.signed_shl(12), m);
    /// ```
    #[must_use]
    fn signed_shl(self, n: u32) -> Self;

    /// Shifts the bits to the right by a specified amount, `n`, copying
    /// the "sign bit" in the most significant bits even for unsigned types.
    ///
    /// This is bitwise equivalent to signed `Shr`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0xFEDCBA9876543210u64;
    /// let m = 0xFFFFEDCBA9876543u64;
    ///
    /// assert_eq!(n.signed_shr(12), m);
    /// ```
    #[must_use]
    fn signed_shr(self, n: u32) -> Self;

    /// Shifts the bits to the left by a specified amount, `n`, filling
    /// zeros in the least significant bits.
    ///
    /// This is bitwise equivalent to unsigned `Shl`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFi64;
    /// let m = 0x3456789ABCDEF000i64;
    ///
    /// assert_eq!(n.unsigned_shl(12), m);
    /// ```
    #[must_use]
    fn unsigned_shl(self, n: u32) -> Self;

    /// Shifts the bits to the right by a specified amount, `n`, filling
    /// zeros in the most significant bits.
    ///
    /// This is bitwise equivalent to unsigned `Shr`.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = -8i8; // 0b11111000
    /// let m = 62i8; // 0b00111110
    ///
    /// assert_eq!(n.unsigned_shr(2), m);
    /// ```
    #[must_use]
    fn unsigned_shr(self, n: u32) -> Self;

    /// Reverses the byte order of the integer.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    /// let m = 0xEFCDAB8967452301u64;
    ///
    /// assert_eq!(n.swap_bytes(), m);
    /// ```
    #[must_use]
    fn swap_bytes(self) -> Self;

    /// Reverses the order of bits in the integer.
    ///
    /// The least significant bit becomes the most significant bit, second least-significant bit
    /// becomes second most-significant bit, etc.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x12345678u32;
    /// let m = 0x1e6a2c48u32;
    ///
    /// assert_eq!(n.reverse_bits(), m);
    /// assert_eq!(0u32.reverse_bits(), 0);
    /// ```
    #[must_use]
    fn reverse_bits(self) -> Self;

    /// Convert an integer from big endian to the target's endianness.
    ///
    /// On big endian this is a no-op. On little endian the bytes are swapped.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    ///
    /// if cfg!(target_endian = "big") {
    ///     assert_eq!(u64::from_be(n), n)
    /// } else {
    ///     assert_eq!(u64::from_be(n), n.swap_bytes())
    /// }
    /// ```
    #[must_use]
    fn from_be(x: Self) -> Self;

    /// Convert an integer from little endian to the target's endianness.
    ///
    /// On little endian this is a no-op. On big endian the bytes are swapped.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    ///
    /// if cfg!(target_endian = "little") {
    ///     assert_eq!(u64::from_le(n), n)
    /// } else {
    ///     assert_eq!(u64::from_le(n), n.swap_bytes())
    /// }
    /// ```
    #[must_use]
    fn from_le(x: Self) -> Self;

    /// Convert `self` to big endian from the target's endianness.
    ///
    /// On big endian this is a no-op. On little endian the bytes are swapped.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    ///
    /// if cfg!(target_endian = "big") {
    ///     assert_eq!(n.to_be(), n)
    /// } else {
    ///     assert_eq!(n.to_be(), n.swap_bytes())
    /// }
    /// ```
    #[must_use]
    fn to_be(self) -> Self;

    /// Convert `self` to little endian from the target's endianness.
    ///
    /// On little endian this is a no-op. On big endian the bytes are swapped.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// let n = 0x0123456789ABCDEFu64;
    ///
    /// if cfg!(target_endian = "little") {
    ///     assert_eq!(n.to_le(), n)
    /// } else {
    ///     assert_eq!(n.to_le(), n.swap_bytes())
    /// }
    /// ```
    #[must_use]
    fn to_le(self) -> Self;

    /// Raises self to the power of `exp`, using exponentiation by squaring.
    ///
    /// # Examples
    ///
    /// ```
    /// use number::Integer;
    ///
    /// assert_eq!(2i32.pow(4), 16);
    /// ```
    #[must_use]
    fn pow(self, exp: u32) -> Self;
}

pub const trait Unsigned:
    [const] Integer + [const] BitOps + [const] SaturatingSigned<Self::Signed>
{
    type Signed: Signed<Unsigned = Self>;
}
pub const trait Signed:
    [const] Integer + [const] Neg<Output = Self> + [const] SaturatingUnsigned<Self::Unsigned>
{
    type Unsigned: Unsigned<Signed = Self>;
}

macro_rules! impl_integer {
    (@ $integer: ident, $unsigned: ident, $signed: ident) => {
        const impl Integer for $integer {
            #[inline]
            fn from_str_radix(s: &str, radix: u32) -> Result<Self, ParseIntError> {
                <$integer>::from_str_radix(s, radix)
            }

            #[inline]
            fn count_ones(self) -> u32 {
                <$integer>::count_ones(self)
            }

            #[inline]
            fn count_zeros(self) -> u32 {
                <$integer>::count_zeros(self)
            }

            #[inline]
            fn leading_ones(self) -> u32 {
                <$integer>::leading_ones(self)
            }

            #[inline]
            fn leading_zeros(self) -> u32 {
                <$integer>::leading_zeros(self)
            }

            #[inline]
            fn trailing_ones(self) -> u32 {
                <$integer>::trailing_ones(self)
            }

            #[inline]
            fn trailing_zeros(self) -> u32 {
                <$integer>::trailing_zeros(self)
            }

            #[inline]
            fn rotate_left(self, n: u32) -> Self {
                <$integer>::rotate_left(self, n)
            }

            #[inline]
            fn rotate_right(self, n: u32) -> Self {
                <$integer>::rotate_right(self, n)
            }

            #[inline]
            fn signed_shl(self, n: u32) -> Self {
                ((self as $signed) << n) as $integer
            }

            #[inline]
            fn signed_shr(self, n: u32) -> Self {
                ((self as $signed) >> n) as $integer
            }

            #[inline]
            fn unsigned_shl(self, n: u32) -> Self {
                ((self as $unsigned) << n) as $integer
            }

            #[inline]
            fn unsigned_shr(self, n: u32) -> Self {
                ((self as $unsigned) >> n) as $integer
            }

            #[inline]
            fn swap_bytes(self) -> Self {
                <$integer>::swap_bytes(self)
            }

            #[inline]
            fn reverse_bits(self) -> Self {
                <$integer>::reverse_bits(self)
            }

            #[inline]
            fn from_be(x: Self) -> Self {
                <$integer>::from_be(x)
            }

            #[inline]
            fn from_le(x: Self) -> Self {
                <$integer>::from_le(x)
            }

            #[inline]
            fn to_be(self) -> Self {
                <$integer>::to_be(self)
            }

            #[inline]
            fn to_le(self) -> Self {
                <$integer>::to_le(self)
            }

            #[inline]
            fn pow(self, exp: u32) -> Self {
                <$integer>::pow(self, exp)
            }
        }
    };
    ($unsigned: ident, $signed: ident) => {
        impl_integer!(@ $unsigned, $unsigned, $signed);
        impl_integer!(@ $signed, $unsigned, $signed);

        const impl Unsigned for $unsigned {
            type Signed = $signed;
        }

        const impl Signed for $signed {
            type Unsigned = $unsigned;
        }
    };
}

impl_integer!(u8, i8);
impl_integer!(u16, i16);
impl_integer!(u32, i32);
impl_integer!(u64, i64);
impl_integer!(u128, i128);
impl_integer!(usize, isize);
