use crate::{Bounds, Line, Point, Rect, Size};
use number::{Number, SaturatingAdd, Signed, Unsigned};
use number::{SaturatingSigned, SaturatingUnsigned};
use std::ops::Add;

/// Translation with a value. Computes self + rhs.
pub trait Translate<Rhs = Self> {
    fn translate(self, rhs: &Rhs) -> Self;
}

impl<N: Number> Translate for Point<N>
where
    Point<N>: Add<Point<N>, Output = Point<N>>,
{
    fn translate(self, rhs: &Point<N>) -> Self {
        Add::add(self, *rhs)
    }
}

impl<N: Number> Translate<Point<N>> for Rect<N>
where
    Rect<N>: Add<Point<N>, Output = Rect<N>>,
{
    fn translate(self, rhs: &Point<N>) -> Self {
        Add::add(self, *rhs)
    }
}

impl<N: Number> Translate<Point<N>> for Bounds<N>
where
    Bounds<N>: Add<Point<N>, Output = Bounds<N>>,
{
    fn translate(self, rhs: &Point<N>) -> Self {
        Add::add(self, *rhs)
    }
}

impl<N: Number> Translate<Point<N>> for Size<N>
where
    Size<N>: Add<Point<N>, Output = Size<N>>,
{
    fn translate(self, rhs: &Point<N>) -> Self {
        Add::add(self, *rhs)
    }
}

impl<N: Number> Translate<Point<N>> for Line<N>
where
    Line<N>: Add<Point<N>, Output = Line<N>>,
{
    fn translate(self, rhs: &Point<N>) -> Self {
        Add::add(self, *rhs)
    }
}

/// Saturating translation with a value. Computes self + rhs, saturating at the numeric bounds instead of overflowing.
pub trait SaturatingTranslate<Rhs = Self> {
    fn saturating_translate(self, rhs: &Rhs) -> Self;
}

impl<N: Number> SaturatingTranslate for Point<N>
where
    Point<N>: SaturatingAdd<Point<N>, Output = Point<N>>,
{
    fn saturating_translate(self, rhs: &Point<N>) -> Self {
        SaturatingAdd::saturating_add(self, *rhs)
    }
}

impl<N: Number> SaturatingTranslate<Point<N>> for Rect<N>
where
    Rect<N>: SaturatingAdd<Point<N>, Output = Rect<N>>,
{
    fn saturating_translate(self, rhs: &Point<N>) -> Self {
        SaturatingAdd::saturating_add(self, *rhs)
    }
}

impl<N: Number> SaturatingTranslate<Point<N>> for Bounds<N>
where
    Bounds<N>: SaturatingAdd<Point<N>, Output = Bounds<N>>,
{
    fn saturating_translate(self, rhs: &Point<N>) -> Self {
        SaturatingAdd::saturating_add(self, *rhs)
    }
}

impl<N: Number> SaturatingTranslate<Point<N>> for Size<N>
where
    Size<N>: SaturatingAdd<Point<N>, Output = Size<N>>,
{
    fn saturating_translate(self, rhs: &Point<N>) -> Self {
        SaturatingAdd::saturating_add(self, *rhs)
    }
}

impl<N: Number> SaturatingTranslate<Point<N>> for Line<N>
where
    Line<N>: SaturatingAdd<Point<N>, Output = Line<N>>,
{
    fn saturating_translate(self, rhs: &Point<N>) -> Self {
        SaturatingAdd::saturating_add(self, *rhs)
    }
}

/// Saturating translation with a signed value. Computes self + rhs, saturating at the numeric bounds instead of overflowing.
pub trait SaturatingTranslateSigned<Rhs = Self> {
    fn saturating_translate_signed(self, rhs: &Rhs) -> Self;
}

impl<N: Number + Unsigned> SaturatingTranslateSigned<Point<N::Signed>> for Point<N> {
    fn saturating_translate_signed(self, by: &Point<N::Signed>) -> Self {
        Self {
            x: self.x.saturating_add_signed(by.x),
            y: self.y.saturating_add_signed(by.y),
        }
    }
}

impl<N: Number + Unsigned> SaturatingTranslateSigned<Point<N::Signed>> for Rect<N> {
    fn saturating_translate_signed(self, by: &Point<N::Signed>) -> Self {
        Self {
            min: self.min.saturating_translate_signed(by),
            max: self.max.saturating_translate_signed(by),
        }
    }
}

impl<N: Number + Unsigned> SaturatingTranslateSigned<Point<N::Signed>> for Bounds<N> {
    fn saturating_translate_signed(self, by: &Point<N::Signed>) -> Self {
        Self {
            origin: self.origin.saturating_translate_signed(by),
            size: self.size,
        }
    }
}

impl<N: Number + Unsigned> SaturatingTranslateSigned<Point<N::Signed>> for Size<N> {
    fn saturating_translate_signed(self, by: &Point<N::Signed>) -> Self {
        Self {
            width: self.width.saturating_add_signed(by.x),
            height: self.height.saturating_add_signed(by.y),
        }
    }
}

impl<N: Number + Unsigned> SaturatingTranslateSigned<Point<N::Signed>> for Line<N> {
    fn saturating_translate_signed(self, by: &Point<N::Signed>) -> Self {
        Self {
            start: self.start.saturating_translate_signed(by),
            end: self.end.saturating_translate_signed(by),
        }
    }
}

/// Saturating translation with an unsigned value. Translates self by rhs, saturating at the numeric bounds instead of overflowing.
pub trait SaturatingTranslateUnsigned<Rhs = Self> {
    fn saturating_translate_unsigned(self, rhs: &Rhs) -> Self;
}

impl<N: Number + Signed> SaturatingTranslateUnsigned<Point<N::Unsigned>> for Point<N> {
    fn saturating_translate_unsigned(self, by: &Point<N::Unsigned>) -> Self {
        Self {
            x: self.x.saturating_add_unsigned(by.x),
            y: self.y.saturating_add_unsigned(by.y),
        }
    }
}

impl<N: Number + Signed> SaturatingTranslateUnsigned<Point<N::Unsigned>> for Rect<N> {
    fn saturating_translate_unsigned(self, by: &Point<N::Unsigned>) -> Self {
        Self {
            min: self.min.saturating_translate_unsigned(by),
            max: self.max.saturating_translate_unsigned(by),
        }
    }
}

impl<N: Number + Signed> SaturatingTranslateUnsigned<Point<N::Unsigned>> for Bounds<N> {
    fn saturating_translate_unsigned(self, by: &Point<N::Unsigned>) -> Self {
        Self {
            origin: self.origin.saturating_translate_unsigned(by),
            size: self.size,
        }
    }
}

impl<N: Number + Signed> SaturatingTranslateUnsigned<Point<N::Unsigned>> for Size<N> {
    fn saturating_translate_unsigned(self, by: &Point<N::Unsigned>) -> Self {
        Self {
            width: self.width.saturating_add_unsigned(by.x),
            height: self.height.saturating_add_unsigned(by.y),
        }
    }
}

impl<N: Number + Signed> SaturatingTranslateUnsigned<Point<N::Unsigned>> for Line<N> {
    fn saturating_translate_unsigned(self, by: &Point<N::Unsigned>) -> Self {
        Self {
            start: self.start.saturating_translate_unsigned(by),
            end: self.end.saturating_translate_unsigned(by),
        }
    }
}
