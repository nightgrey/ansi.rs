use crate::ColorSpace;
use derive_more::Display;
use maybe::{Maybe, MaybeConst};
use std::fmt::Debug;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Sub, SubAssign};
use std::str::FromStr;
use thiserror::Error;

/// A terminal color.
///
/// Either one of the sixteen [`ColorSpace::Base`] colors (the eight "normal"
/// and eight "bright" variants), an index into the 256-color
/// [`ColorSpace::Extended`] palette, an explicit [`ColorSpace::Rgb`] triple,
/// or [`Color::None`] when no color is set.
///
/// The bit-style operators treat a color as a single-valued "slot":
/// [`BitAnd`](std::ops::BitAnd) keeps a color only when both sides agree,
/// [`BitOr`](std::ops::BitOr) keeps the non-`None` side, and
/// [`Sub`](std::ops::Sub) returns the left side unless the right side is
/// `None`.
#[derive_const(Eq, Clone, PartialEq, MaybeConst)]
#[derive(Copy, Default, Display, Hash)]
pub enum Color {
    /// RGB (0,0,0)
    Black,
    /// RGB (128,0,0)
    Red,
    /// RGB (0,128,0)
    Green,
    /// RGB (128,128,0)
    Yellow,
    /// RGB (0,0,128)
    Blue,
    /// RGB (128,0,128)
    Magenta,
    /// RGB (0,128,128)
    Cyan,
    /// RGB (192,192,192)
    White,
    /// RGB (127,127,127)
    BrightBlack,
    /// RGB (255,0,0)
    BrightRed,
    /// RGB (0,255,0)
    BrightGreen,
    /// RGB (255,255,0)
    BrightYellow,
    /// RGB (0,0,255)
    BrightBlue,
    /// RGB (255,0,255)
    BrightMagenta,
    /// RGB (0,255,255)
    BrightCyan,
    /// RGB (255,255,255)
    BrightWhite,
    /// A color from the 256-color extended palette.
    #[display("Index({_0})")]
    Index(u8),
    /// An explicit 24-bit RGB color.
    #[display("Rgb({_0}, {_1}, {_2})")]
    Rgb(u8, u8, u8),
    /// No color set.
    #[default]
    None,
}

const impl Color {
    /// The palette index of a base or extended color, or `None` for RGB and
    /// [`Color::None`].
    #[inline]
    #[must_use]
    pub fn index(&self) -> Option<u8> {
        match self {
            Color::None => None,
            Color::Black => Some(0),
            Color::Red => Some(1),
            Color::Green => Some(2),
            Color::Yellow => Some(3),
            Color::Blue => Some(4),
            Color::Magenta => Some(5),
            Color::Cyan => Some(6),
            Color::White => Some(7),
            Color::BrightBlack => Some(8),
            Color::BrightRed => Some(9),
            Color::BrightGreen => Some(10),
            Color::BrightYellow => Some(11),
            Color::BrightBlue => Some(12),
            Color::BrightMagenta => Some(13),
            Color::BrightCyan => Some(14),
            Color::BrightWhite => Some(15),
            Color::Index(i) => Some(*i),
            Color::Rgb(_, _, _) => None,
        }
    }

    /// The color common to both sides: a color only when the two are equal,
    /// [`Color::None`] otherwise (including when either is `None`).
    #[inline]
    #[must_use]
    pub fn intersection(self, other: Self) -> Self {
        match (self, other) {
            (Color::None, _) | (_, Color::None) => Color::None,
            (a, b) if a == b => a,
            _ => Color::None,
        }
    }

    /// `self` with `rhs` removed: `self` unless `rhs` is `None` (in which case
    /// nothing is removed) or the two differ (in which case the result is
    /// `None`).
    #[inline]
    #[must_use]
    pub fn difference(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Color::None, _) => Color::None,
            (x, Color::None) => x,
            (_a, _b) => Color::None,
        }
    }

    /// The first non-`None` color: `self` if it is set, otherwise `other`.
    #[inline]
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        match (self, other) {
            (x, Color::None) | (Color::None, x) => x,
            (_, x) => x,
        }
    }

    /// The color space this color belongs to.
    #[must_use]
    pub fn color_space(&self) -> ColorSpace {
        match self {
            Color::None => ColorSpace::None,
            Color::Index(_) => ColorSpace::Extended,
            Color::Rgb(_, _, _) => ColorSpace::Rgb,
            _ => ColorSpace::Base,
        }
    }
}

const impl From<u32> for Color {
    /// Interpret the low 24 bits of a packed 0xRRGGBB value as an RGB color.
    fn from(value: u32) -> Self {
        Color::Rgb(
            ((value >> 16) & 0xFF) as u8,
            ((value >> 8) & 0xFF) as u8,
            (value & 0xFF) as u8,
        )
    }
}

const impl From<(u8, u8, u8)> for Color {
    fn from(value: (u8, u8, u8)) -> Self {
        Color::Rgb(value.0, value.1, value.2)
    }
}

const impl From<u8> for Color {
    /// The sixteen base colors for `0..=15`, and a palette index above that.
    fn from(value: u8) -> Self {
        match value {
            0 => Color::Black,
            1 => Color::Red,
            2 => Color::Green,
            3 => Color::Yellow,
            4 => Color::Blue,
            5 => Color::Magenta,
            6 => Color::Cyan,
            7 => Color::White,
            8 => Color::BrightBlack,
            9 => Color::BrightRed,
            10 => Color::BrightGreen,
            11 => Color::BrightYellow,
            12 => Color::BrightBlue,
            13 => Color::BrightMagenta,
            14 => Color::BrightCyan,
            15 => Color::BrightWhite,
            16..=255 => Color::Index(value),
        }
    }
}

impl Debug for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Color::{self}")
    }
}

/// Keep `self` only where it equals `rhs` (see [`Color::intersection`]).
const impl BitAnd for Color {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        self.intersection(rhs)
    }
}

const impl BitAndAssign for Color {
    fn bitand_assign(&mut self, rhs: Self) {
        *self = *self & rhs;
    }
}

/// Keep the non-`None` color (see [`Color::union`]).
const impl BitOr for Color {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

const impl BitOrAssign for Color {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

/// Remove `rhs` from `self` (see [`Color::difference`]).
const impl Sub for Color {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        self.difference(rhs)
    }
}

const impl SubAssign for Color {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

pub use csscolorparser::ParseColorError;

impl FromStr for Color {
    type Err = ParseColorError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let [r, g, b, a] = csscolorparser::parse(s)?.to_rgba8();
        Ok(Color::Rgb(r, g, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intersection() {
        for (lhs, rhs, expected) in [
            (Color::None, Color::Black, Color::None),
            (Color::None, Color::None, Color::None),
            (Color::Black, Color::None, Color::None),
            (Color::Black, Color::Black, Color::Black),
        ] {
            assert_eq!(
                lhs.intersection(rhs),
                expected,
                "{:?}.intersection({:?})",
                lhs,
                rhs
            );
        }
    }

    #[test]
    fn test_union() {
        for (lhs, rhs, expected) in [
            (Color::None, Color::None, Color::None),
            (Color::None, Color::Black, Color::Black),
            (Color::Black, Color::None, Color::Black),
            (Color::Black, Color::Black, Color::Black),
        ] {
            assert_eq!(lhs.union(rhs), expected, "{:?}.union({:?})", lhs, rhs);
        }
    }

    #[test]
    fn test_difference() {
        for (lhs, rhs, expected) in [
            (Color::None, Color::None, Color::None),
            (Color::None, Color::Black, Color::None),
            (Color::Black, Color::None, Color::Black),
            (Color::Black, Color::Blue, Color::None),
        ] {
            assert_eq!(
                lhs.difference(rhs),
                expected,
                "{:?}.difference({:?})",
                lhs,
                rhs
            );
        }
    }

    #[test]
    fn test_index_roundtrip() {
        for i in 0..=15u8 {
            let color = Color::from(i);
            assert_eq!(color.index(), Some(i));
            assert_eq!(Color::from(color.index().unwrap()), color);
        }
        assert_eq!(Color::from(192u8).index(), Some(192));
        assert_eq!(Color::Rgb(1, 2, 3).index(), None);
        assert_eq!(Color::None.index(), None);
    }

    #[test]
    fn test_color_space() {
        assert_eq!(Color::None.color_space(), ColorSpace::None);
        assert_eq!(Color::Red.color_space(), ColorSpace::Base);
        assert_eq!(Color::Index(100).color_space(), ColorSpace::Extended);
        assert_eq!(Color::Rgb(1, 2, 3).color_space(), ColorSpace::Rgb);
    }
}
