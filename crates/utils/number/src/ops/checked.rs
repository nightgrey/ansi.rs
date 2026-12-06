use std::ops::{Add, Div, Mul, Rem, Shl, Shr, Sub};

pub const trait CheckedOps<Rhs = Self>:
    CheckedAdd<Rhs> + CheckedSub<Rhs> + CheckedMul<Rhs> + CheckedDiv<Rhs> + CheckedNeg<Rhs>
{
}

pub const trait CheckedAdd<Rhs = Self>: Sized {
    type Output;
    /// Checked integer addition. Computes `self + rhs`, returning `None`
    /// if overflow occurred.
    fn checked_add(self, rhs: Rhs) -> Option<Self::Output>;
}

/// Performs subtraction that returns `None` instead of wrapping around on underflow.
pub const trait CheckedSub<Rhs = Self>: Sized {
    type Output;
    /// Subtracts two numbers, checking for underflow. If underflow happens,
    /// `None` is returned.
    fn checked_sub(self, rhs: Rhs) -> Option<Self::Output>;
}

/// Performs multiplication that returns `None` instead of wrapping around on underflow or
/// overflow.
pub const trait CheckedMul<Rhs = Self>: Sized {
    type Output;
    
    /// Multiplies two numbers, checking for underflow or overflow. If underflow
    /// or overflow happens, `None` is returned.
    fn checked_mul(self, rhs: Rhs) -> Option<Self::Output>;
}

/// Performs division that returns `None` instead of panicking on division by zero and instead of
/// wrapping around on underflow and overflow.
pub const trait CheckedDiv<Rhs = Self>: Sized {
    type Output;
    
    /// Divides two numbers, checking for underflow, overflow and division by
    /// zero. If any of that happens, `None` is returned.
    fn checked_div(self, rhs: Rhs) -> Option<Self::Output>;
}

/// Performs an integral remainder that returns `None` instead of panicking on division by zero and
/// instead of wrapping around on underflow and overflow.
pub const trait CheckedRem<Rhs = Self>: Sized {
    type Output;
    
    /// Finds the remainder of dividing two numbers, checking for underflow, overflow and division
    /// by zero. If any of that happens, `None` is returned.
    fn checked_rem(self, rhs: Rhs) -> Option<Self::Output>;
}

/// Performs negation that returns `None` if the result can't be represented.
pub const trait CheckedNeg<Rhs = Self>: Sized {
    type Output;
    
    /// Negates a number, returning `None` for results that can't be represented, like signed `MIN`
    /// values that can't be positive, or non-zero unsigned values that can't be negative.
    fn checked_neg(self) -> Option<Self::Output>;
}

/// Performs a left shift that returns `None` on shifts larger than
/// or equal to the type width.
pub const trait CheckedShl<Rhs = u32>: Sized {
    type Output;
    
    /// Checked shift left. Computes `self << rhs`, returning `None`
    /// if `rhs` is larger than or equal to the number of bits in `self`.
    fn checked_shl(self, rhs: Rhs) -> Option<Self::Output>;
}

/// Performs a right shift that returns `None` on shifts larger than
/// or equal to the type width.
pub const trait CheckedShr<Rhs = u32>: Sized {
    type Output;
    
    /// Checked shift right. Computes `self >> rhs`, returning `None`
    /// if `rhs` is larger than or equal to the number of bits in `self`.
    fn checked_shr(self, rhs: Rhs) -> Option<Self::Output>;
}

macro_rules! checked_impl {
    ( $ T: ty) => {
        const impl CheckedOps for $T {}
        const impl CheckedAdd for $T {
            type Output = Self;
            fn checked_add(self, rhs: Self) -> Option<Self::Output> {
                Self::checked_add(self, rhs)
            }
        }

        const impl CheckedSub for $T {
            type Output = Self;
            fn checked_sub(self, rhs: Self) -> Option<Self::Output> {
                Self::checked_sub(self, rhs)
            }
        }

        const impl CheckedMul for $T {
            type Output = Self;
            fn checked_mul(self, rhs: Self) -> Option<Self::Output> {
                Self::checked_mul(self, rhs)
            }
        }

        const impl CheckedDiv for $T {
            type Output = Self;
            fn checked_div(self, rhs: Self) -> Option<Self::Output> {
                Self::checked_div(self, rhs)
            }
        }

        const impl CheckedRem for $T {
            type Output = Self;
            fn checked_rem(self, rhs: Self) -> Option<Self::Output> {
                Self::checked_rem(self, rhs)
            }
        }

        const impl CheckedNeg for $T {
            type Output = Self;
            fn checked_neg(self) -> Option<Self::Output> {
                Self::checked_neg(self)
            }
        }

        const impl CheckedShl for $T {
            type Output = Self;
            fn checked_shl(self, rhs: u32) -> Option<Self::Output> {
                Self::checked_shl(self, rhs)
            }
        }

        const impl CheckedShr for $T {
            type Output = Self;
            fn checked_shr(self, rhs: u32) -> Option<Self::Output> {
                Self::checked_shr(self, rhs)
            }
        }
    };
}

checked_impl!(u8);
checked_impl!(u16);
checked_impl!(u32);
checked_impl!(u64);
checked_impl!(usize);
checked_impl!(u128);
checked_impl!(i8);
checked_impl!(i16);
checked_impl!(i32);
checked_impl!(i64);
checked_impl!(isize);
checked_impl!(i128);
