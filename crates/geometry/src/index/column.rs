use crate::{Point, Row};
use derive_more::{Deref, DerefMut};
use number::Number;
use std::fmt::{Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::marker::Destruct;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Sub, SubAssign};
use std::str::FromStr;

/// A column in index coordinates.
#[derive_const(Deref, DerefMut)]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct Column<T = u16>(pub T);

const impl<T> Column<T> {
    #[must_use]
    pub fn into_inner(self) -> T
    where
        T: [const] Destruct,
    {
        self.0
    }
}

impl<T: Number + Hash> Hash for Column<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Hash::hash(&self.0, state)
    }
}
const impl<T: [const] Default> Default for Column<T> {
    fn default() -> Self {
        Self(Default::default())
    }
}
impl<T: Number> Debug for Column<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Column").field(&self.0).finish()
    }
}
const impl<T: Number> AsRef<T> for Column<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}
const impl<T: Number> From<T> for Column<T> {
    fn from(t: T) -> Self {
        Self(t)
    }
}
const impl<T: [const] FromStr + [const] Number> FromStr for Column<T> {
    type Err = <T as FromStr>::Err;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        FromStr::from_str(s).map(Self)
    }
}
impl<T: Display> Display for Column<T> {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}
const impl<T: [const] Add<T, Output = T> + [const] Destruct> Add for Column<T> {
    type Output = Self;
    fn add(self, other: Self) -> Self::Output {
        Self(self.0 + other.0)
    }
}
const impl<T: [const] AddAssign + [const] Destruct> AddAssign for Column<T> {
    fn add_assign(&mut self, other: Self) {
        self.0 += other.0;
    }
}
const impl<T: [const] Sub<T, Output = T> + [const] Destruct> Sub for Column<T> {
    type Output = Self;
    fn sub(self, other: Self) -> Self::Output {
        Self(self.0 - other.0)
    }
}
const impl<T: [const] SubAssign + [const] Destruct> SubAssign for Column<T> {
    fn sub_assign(&mut self, other: Self) {
        self.0 -= other.0;
    }
}
const impl<T: [const] Mul<T, Output = T> + [const] Destruct> Mul for Column<T> {
    type Output = Self;
    fn mul(self, other: Self) -> Self::Output {
        Self(self.0 * other.0)
    }
}
const impl<T: [const] MulAssign + [const] Destruct> MulAssign for Column<T> {
    fn mul_assign(&mut self, other: Self) {
        self.0 *= other.0;
    }
}
const impl<T: [const] Div<T, Output = T> + [const] Destruct> Div for Column<T> {
    type Output = Self;
    fn div(self, other: Self) -> Self::Output {
        Self(self.0 / other.0)
    }
}
const impl<T: [const] DivAssign + [const] Destruct> DivAssign for Column<T> {
    fn div_assign(&mut self, other: Self) {
        self.0 /= other.0;
    }
}
const impl From<Column> for Point {
    fn from(value: Column) -> Self {
        Point::new(value.into_inner(), 0)
    }
}
const impl From<Point> for Column {
    fn from(value: Point) -> Self {
        Column(value.x)
    }
}
