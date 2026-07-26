use crate::{Bounds, Point, Rect, Size};
use number::saturating_extra::{SaturatingSigned, SaturatingUnsigned};
use number::{Number, SaturatingAdd};
use std::ops::Add;

/// Translation with a value. Computes self + rhs.
pub trait Translate<Rhs = Self> {
    fn translate(self, rhs: &Rhs) -> Self;
}

/// Saturating translation with a signed value. Computes self + rhs, saturating at the numeric bounds instead of overflowing.
pub trait SaturatingTranslate<Rhs = Self> {
    fn saturating_translate(self, rhs: &Rhs) -> Self;
}

/// Saturating translation with a signed value. Computes self + rhs, saturating at the numeric bounds instead of overflowing.
pub trait SaturatingTranslateSigned<Rhs = Self> {
    fn saturating_translate_signed(self, rhs: &Rhs) -> Self;
}

/// Saturating translation with an unsigned value. Translates self by rhs, saturating at the numeric bounds instead of overflowing.
pub trait SaturatingTranslateUnsigned<Rhs = Self> {
    fn saturating_translate_unsigned(self, rhs: &Rhs) -> Self;
}

impl<N: Add<Output = N> + Copy> Translate for Point<N> {
    fn translate(self, by: &Self) -> Self {
        Add::add(self, *by)
    }
}
impl<N: SaturatingAdd<N, Output = N> + Copy> SaturatingTranslate for Point<N> {
    fn saturating_translate(self, by: &Self) -> Self {
        SaturatingAdd::saturating_add(self, *by)
    }
}

impl<T: SaturatingSigned> SaturatingTranslateSigned<Point<T::Signed>> for Point<T> {
    fn saturating_translate_signed(self, by: &Point<T::Signed>) -> Self {
        Self {
            x: self.x.saturating_add_signed(by.x),
            y: self.y.saturating_add_signed(by.y),
        }
    }
}

impl<T: SaturatingUnsigned> SaturatingTranslateUnsigned<Point<T::Unsigned>> for Point<T> {
    fn saturating_translate_unsigned(self, by: &Point<T::Unsigned>) -> Self {
        Self {
            x: self.x.saturating_add_unsigned(by.x),
            y: self.y.saturating_add_unsigned(by.y),
        }
    }
}
impl<N: Add<Output = N> + Copy> Translate<Point<N>> for Rect<N> {
    fn translate(self, by: &Point<N>) -> Self {
        Self {
            min: self.min.translate(by),
            max: self.max.translate(by),
        }
    }
}

impl<N: SaturatingAdd<N, Output = N> + Copy> SaturatingTranslate<Point<N>> for Rect<N> {
    fn saturating_translate(self, by: &Point<N>) -> Self {
        Self {
            min: self.min.saturating_translate(by),
            max: self.max.saturating_translate(by),
        }
    }
}
impl<T: SaturatingSigned> SaturatingTranslateSigned<Point<T::Signed>> for Rect<T> {
    fn saturating_translate_signed(self, by: &Point<T::Signed>) -> Self {
        Self {
            min: self.min.saturating_translate_signed(by),
            max: self.max.saturating_translate_signed(by),
        }
    }
}

impl<T: SaturatingUnsigned> SaturatingTranslateUnsigned<Point<T::Unsigned>> for Rect<T> {
    fn saturating_translate_unsigned(self, by: &Point<T::Unsigned>) -> Self {
        Self {
            min: self.min.saturating_translate_unsigned(by),
            max: self.max.saturating_translate_unsigned(by),
        }
    }
}

impl<N: Add<Output = N> + Copy> Translate<Point<N>> for Bounds<N> {
    fn translate(self, by: &Point<N>) -> Self {
        Self {
            origin: self.origin.translate(by),
            size: self.size,
        }
    }
}

impl<N: SaturatingAdd<N, Output = N> + Copy> SaturatingTranslate<Point<N>> for Bounds<N> {
    fn saturating_translate(self, by: &Point<N>) -> Self {
        Self {
            origin: self.origin.translate(by),
            size: self.size,
        }
    }
}

impl<T: SaturatingSigned> SaturatingTranslateSigned<Point<T::Signed>> for Bounds<T> {
    fn saturating_translate_signed(self, by: &Point<T::Signed>) -> Self {
        Self {
            origin: self.origin.saturating_translate_signed(by),
            size: self.size,
        }
    }
}

impl<T: SaturatingUnsigned> SaturatingTranslateUnsigned<Point<T::Unsigned>> for Bounds<T> {
    fn saturating_translate_unsigned(self, by: &Point<T::Unsigned>) -> Self {
        Self {
            origin: self.origin.saturating_translate_unsigned(by),
            size: self.size,
        }
    }
}
impl<N: Add<Output = N> + Copy> Translate<Point<N>> for Size<N> {
    fn translate(self, by: &Point<N>) -> Self {
        Self {
            width: self.width.add(by.x),
            height: self.height.add(by.y),
        }
    }
}

impl<N: SaturatingAdd<N, Output = N> + Copy> SaturatingTranslate<Point<N>> for Size<N> {
    fn saturating_translate(self, by: &Point<N>) -> Self {
        Self {
            width: self.width.saturating_add(by.x),
            height: self.height.saturating_add(by.y),
        }
    }
}

impl<T: SaturatingSigned> SaturatingTranslateSigned<Point<T::Signed>> for Size<T> {
    fn saturating_translate_signed(self, by: &Point<T::Signed>) -> Self {
        Self {
            width: self.width.saturating_add_signed(by.x),
            height: self.height.saturating_add_signed(by.y),
        }
    }
}

impl<T: SaturatingUnsigned> SaturatingTranslateUnsigned<Point<T::Unsigned>> for Size<T> {
    fn saturating_translate_unsigned(self, by: &Point<T::Unsigned>) -> Self {
        Self {
            width: self.width.saturating_add_unsigned(by.x),
            height: self.height.saturating_add_unsigned(by.y),
        }
    }
}
