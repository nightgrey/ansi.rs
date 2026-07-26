use std::ops::Add;
use number::saturating_extra::SaturatingSigned;
use number::SaturatingAdd;
use crate::{Point, Rect};

/// Trait for types that can be translated.
pub trait Translate<Rhs = Self> {
    fn translate(self, rhs: &Rhs) -> Self;
}

/// Saturating translation with a signed value. Computes self + rhs, saturating at the numeric bounds instead of overflowing.
pub trait TranslateSigned<Rhs = Self> {
    fn translate_signed(self, rhs: &Rhs) -> Self;
}

/// Saturating translation with an unsigned value. Translates self by rhs, saturating at the numeric bounds instead of overflowing.
pub trait TranslateUnsigned<Rhs = Self> {
    fn translate_unsigned(self, rhs: &Rhs) -> Self;
}

impl<T: SaturatingAdd<T, Output = T> + Copy> Translate for Point<T> {
    fn translate(self, by: &Point<T>) -> Self {
        Self {
            x: self.x.saturating_add(by.x),
            y: self.y.saturating_add(by.y),
        }
    }
}

impl<T: SaturatingSigned> TranslateSigned<Point<T::Signed>> for Point<T> {
    fn translate_signed(self, by: &Point<T::Signed>) -> Self {
        Self {
            x: self.x.saturating_add_signed(by.x),
            y: self.y.saturating_add_signed(by.y),
        }
    }
}

impl<T: SaturatingAdd<T, Output = T> + Copy> Translate<T> for Point<T> {
    fn translate(self, by: &T) -> Self {
        Self {
            x: self.x.saturating_add(*by),
            y: self.y.saturating_add(*by),
        }
    }
}

impl<T: Add<T, Output = T> + Copy> Translate<Point<T>> for Rect<T> {
    fn translate(self, by: &Point<T>) -> Self {
        Self {
            min: self.min + *by,
            max: self.max + *by,
        }
    }
}