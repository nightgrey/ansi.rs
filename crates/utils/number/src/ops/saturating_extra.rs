use crate::{Signed, Unsigned};

pub const trait SaturatingSigned<Rhs> {
    fn saturating_add_signed(self, rhs: Rhs) -> Self;
    fn saturating_sub_signed(self, rhs: Rhs) -> Self;
    fn saturating_cast_signed(self) -> Rhs;
}

pub const trait SaturatingUnsigned<Rhs> {
    fn saturating_add_unsigned(self, rhs: Rhs) -> Self;
    fn saturating_sub_unsigned(self, rhs: Rhs) -> Self;
    fn saturating_cast_unsigned(self) -> Rhs;
}

macro_rules! impl_integer {
    ($unsigned: ident, $signed: ident) => {
        const impl SaturatingSigned<<$unsigned as Unsigned>::Signed> for $unsigned {
            fn saturating_add_signed(self, rhs: <$unsigned as Unsigned>::Signed) -> Self {
                $unsigned::saturating_add_signed(self, rhs)
            }
            fn saturating_sub_signed(self, rhs: <$unsigned as Unsigned>::Signed) -> Self {
                $unsigned::saturating_sub_signed(self, rhs)
            }
            fn saturating_cast_signed(self) -> <$unsigned as Unsigned>::Signed {
                $unsigned::saturating_cast_signed(self)
            }
        }

        const impl SaturatingUnsigned<<$signed as Signed>::Unsigned> for $signed {
            fn saturating_add_unsigned(self, rhs: <$signed as Signed>::Unsigned) -> Self {
                $signed::saturating_add_unsigned(self, rhs)
            }
            fn saturating_sub_unsigned(self, rhs: <$signed as Signed>::Unsigned) -> Self {
                $signed::saturating_sub_unsigned(self, rhs)
            }
            fn saturating_cast_unsigned(self) -> <$signed as Signed>::Unsigned {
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
