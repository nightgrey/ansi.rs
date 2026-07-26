use crate::{Signed, Unsigned};

pub const trait SaturatingSigned: [const] Unsigned {
    fn saturating_add_signed(self, other: Self::Signed) -> Self;
    fn saturating_sub_signed(self, other: Self::Signed) -> Self;
    fn saturating_cast_signed(self) -> Self::Signed;
}

pub const trait SaturatingUnsigned: [const] Signed {
    fn saturating_add_unsigned(self, other: Self::Unsigned) -> Self;
    fn saturating_sub_unsigned(self, other: Self::Unsigned) -> Self;
    fn saturating_cast_unsigned(self) -> Self::Unsigned;
}

macro_rules! impl_integer {
    ($unsigned: ident, $signed: ident) => {
        const impl SaturatingSigned for $unsigned {
            fn saturating_add_signed(self, other: Self::Signed) -> Self {
                $unsigned::saturating_add_signed(self, other)
            }
            fn saturating_sub_signed(self, other: Self::Signed) -> Self {
                $unsigned::saturating_sub_signed(self, other)
            }
            fn saturating_cast_signed(self) -> Self::Signed {
                $unsigned::saturating_cast_signed(self)
            }
        }

        const impl SaturatingUnsigned for $signed {
            fn saturating_add_unsigned(self, other: Self::Unsigned) -> Self {
                $signed::saturating_add_unsigned(self, other)
            }
            fn saturating_sub_unsigned(self, other: Self::Unsigned) -> Self {
                $signed::saturating_sub_unsigned(self, other)
            }
            fn saturating_cast_unsigned(self) -> Self::Unsigned {
                $signed::saturating_cast_unsigned(self)
            }
        }
    };
}

impl_integer!(u8, i8);
impl_integer!(u16, i16);
impl_integer!(u32, i32);
impl_integer!(u64, i64);
impl_integer!(u128, i128);
impl_integer!(usize, isize);
