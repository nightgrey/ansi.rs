use crate::Point;
use derive_more::{Deref, DerefMut};
use number::Number;
use std::fmt::{Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::marker::Destruct;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Sub, SubAssign};
use std::str::FromStr;

/// A row in index coordinates.
#[derive_const(Deref, DerefMut)]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct Row<T = u16>(pub T);

const impl<T> Row<T> {
    #[must_use]
    pub fn into_inner(self) -> T
    where
        T: [const] Destruct,
    {
        self.0
    }
}

impl<T: Number + Hash> Hash for Row<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Hash::hash(&self.0, state)
    }
}
const impl<T: [const] Default> Default for Row<T> {
    fn default() -> Self {
        Self(Default::default())
    }
}
impl<T: Number> Debug for Row<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Row").field(&self.0).finish()
    }
}
const impl<T: Number> AsRef<T> for Row<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}
const impl<T: Number> From<T> for Row<T> {
    fn from(t: T) -> Self {
        Self(t)
    }
}
const impl<T: [const] FromStr + [const] Number> FromStr for Row<T> {
    type Err = <T as FromStr>::Err;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        FromStr::from_str(s).map(Self)
    }
}
impl<T: Display> Display for Row<T> {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}
const impl<T: [const] Add<T, Output = T> + [const] Destruct> Add for Row<T> {
    type Output = Self;
    fn add(self, other: Self) -> Self::Output {
        Self(self.0 + other.0)
    }
}
const impl<T: [const] AddAssign + [const] Destruct> AddAssign for Row<T> {
    fn add_assign(&mut self, other: Self) {
        self.0 += other.0;
    }
}
const impl<T: [const] Sub<T, Output = T> + [const] Destruct> Sub for Row<T> {
    type Output = Self;
    fn sub(self, other: Self) -> Self::Output {
        Self(self.0 - other.0)
    }
}
const impl<T: [const] SubAssign + [const] Destruct> SubAssign for Row<T> {
    fn sub_assign(&mut self, other: Self) {
        self.0 -= other.0;
    }
}
const impl<T: [const] Mul<T, Output = T> + [const] Destruct> Mul for Row<T> {
    type Output = Self;
    fn mul(self, other: Self) -> Self::Output {
        Self(self.0 * other.0)
    }
}
const impl<T: [const] MulAssign + [const] Destruct> MulAssign for Row<T> {
    fn mul_assign(&mut self, other: Self) {
        self.0 *= other.0;
    }
}
const impl<T: [const] Div<T, Output = T> + [const] Destruct> Div for Row<T> {
    type Output = Self;
    fn div(self, other: Self) -> Self::Output {
        Self(self.0 / other.0)
    }
}
const impl<T: [const] DivAssign + [const] Destruct> DivAssign for Row<T> {
    fn div_assign(&mut self, other: Self) {
        self.0 /= other.0;
    }
}
const impl From<Row> for Point {
    fn from(value: Row) -> Self {
        Point::new(0, value.into_inner())
    }
}
const impl From<Point> for Row {
    fn from(value: Point) -> Self {
        Row(value.y)
    }
}
