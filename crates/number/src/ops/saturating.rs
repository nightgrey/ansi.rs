use std::num::Saturating;
use std::ops::{Add, Div, Mul, Rem, Sub};
pub const trait SaturatingOps<Rhs = Self>:
    [const] SaturatingAdd<Rhs>
    + [const] SaturatingSub<Rhs>
    + [const] SaturatingMul<Rhs>
    + [const] SaturatingDiv<Rhs>
    + [const] SaturatingRem<Rhs>
{
}

pub const trait SaturatingAdd<Rhs = Self>: Sized + [const] Add<Rhs, Output = Self> {
    #[must_use]
    fn saturating_add(self, other: Rhs) -> Self;
}
pub const trait SaturatingSub<Rhs = Self>: Sized + [const] Sub<Self, Output = Self> {
    #[must_use]
    fn saturating_sub(self, other: Rhs) -> Self;
}

pub const trait SaturatingMul<Rhs = Self>: Sized + [const] Mul<Self, Output = Self> {
    #[must_use]
    fn saturating_mul(self, other: Rhs) -> Self;
}

pub const trait SaturatingDiv<Rhs = Self>: Sized + [const] Div<Self, Output = Self> {
    #[must_use]
    fn saturating_div(self, other: Rhs) -> Self;
}

pub const trait SaturatingRem<Rhs = Self>: Sized + [const] Rem<Self, Output = Self> {
    #[must_use]
    fn saturating_rem(self, other: Rhs) -> Self;
}

macro_rules! saturating_impl {
    ( $ T: ty) => {
        const impl SaturatingOps for $T {}

        const impl SaturatingAdd for $T {
            fn saturating_add(self, rhs: Self) -> Self {
                (Saturating(self) + Saturating(rhs)).0
            }
        }

        const impl SaturatingSub for $T {
            fn saturating_sub(self, rhs: Self) -> Self {
                (Saturating(self) - Saturating(rhs)).0
            }
        }

        const impl SaturatingMul for $T {
            fn saturating_mul(self, rhs: Self) -> Self {
                (Saturating(self) * Saturating(rhs)).0
            }
        }

        const impl SaturatingRem for $T {
            fn saturating_rem(self, rhs: Self) -> Self {
                (Saturating(self) % Saturating(rhs)).0
            }
        }

        const impl SaturatingDiv for $T {
            fn saturating_div(self, rhs: Self) -> Self {
                (Saturating(self) / Saturating(rhs)).0
            }
        }
    };
}

saturating_impl!(u8);
saturating_impl!(u16);
saturating_impl!(u32);
saturating_impl!(u64);
saturating_impl!(usize);
saturating_impl!(u128);
saturating_impl!(i8);
saturating_impl!(i16);
saturating_impl!(i32);
saturating_impl!(i64);
saturating_impl!(isize);
saturating_impl!(i128);
