
#[derive(Copy, Debug)]
#[derive_const(Clone, Default, PartialEq, Eq)]
pub struct Sides<T = u16> {
    pub h: T,
    pub v: T,
}

impl<T> Sides<T> {
    /// Create a new axis.
    pub const fn new(h: T, v: T) -> Self {
        Self {
            h,
            v,
        }
    }

    pub const fn both(value: T) -> Self
    where
        T: Copy,
    {
        Self {
            h: value,
            v: value,
        }
    }

    pub fn transpose(self) -> Self {
        Self {
            h: self.v,
            v: self.h,
        }
    }
}
