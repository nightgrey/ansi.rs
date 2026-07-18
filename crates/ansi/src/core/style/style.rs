use crate::{Attribute, Color};
use maybe::Maybe;
use std::cmp::PartialEq;
use std::fmt::{Debug, from_fn};
use std::marker::Destruct;
use std::ops::{
    BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not, Sub, SubAssign,
};

#[derive_const(Eq, Clone, PartialEq)]
#[derive(Copy, Hash)]
pub struct Style {
    pub attributes: Attribute,
    pub foreground: Color,
    pub background: Color,
}
#[allow(non_upper_case_globals)]
const impl Style {
    pub const None: Style = Self {
        attributes: Attribute::None,
        foreground: Color::None,
        background: Color::None,
    };

    pub const Bold: Self = Self {
        attributes: Attribute::Bold,
        ..Self::None
    };

    pub const Faint: Self = Self {
        attributes: Attribute::Faint,
        ..Self::None
    };

    pub const Italic: Self = Self {
        attributes: Attribute::Italic,
        ..Self::None
    };

    pub const Underline: Self = Self {
        attributes: Attribute::Underline,
        ..Self::None
    };

    pub const Blink: Self = Self {
        attributes: Attribute::Blink,
        ..Self::None
    };

    pub const RapidBlink: Self = Self {
        attributes: Attribute::RapidBlink,
        ..Self::None
    };

    pub const Reverse: Self = Self {
        attributes: Attribute::Inverse,
        ..Self::None
    };

    pub const Conceal: Self = Self {
        attributes: Attribute::Invisible,
        ..Self::None
    };

    pub const Strikethrough: Self = Self {
        attributes: Attribute::Strikethrough,
        ..Self::None
    };

    pub const Frame: Self = Self {
        attributes: Attribute::Frame,
        ..Self::None
    };

    pub const Encircle: Self = Self {
        attributes: Attribute::Encircle,
        ..Self::None
    };

    pub const Overline: Self = Self {
        attributes: Attribute::Overline,
        ..Self::None
    };

    #[must_use]
    pub fn new() -> Self {
        Self::None
    }

    #[must_use]
    pub fn from_attribute(attribute: Attribute) -> Self {
        Self {
            attributes: attribute,
            foreground: Color::None,
            background: Color::None,
        }
    }

    /// Returns `true` if the given attribute flag is currently set.
    ///
    /// # Example
    /// ```
    /// use ansi::{Attribute, Style};
    /// let s = Style::default().bold();
    /// assert!(s.contains(Attribute::Bold));
    /// ```
    #[inline]
    #[must_use]
    pub fn contains(&self, attribute: Attribute) -> bool {
        self.attributes.contains(attribute)
    }

    /// Insert attribute flags.
    pub fn insert(&mut self, attributes: Attribute) {
        self.attributes.insert(attributes);
    }

    /// Remove attribute flags.
    #[inline]
    pub fn remove(&mut self, attributes: Attribute) {
        self.attributes.remove(attributes);
    }

    /// Set additional attribute flags.
    #[must_use]
    pub fn with(mut self, attributes: Attribute) -> Self {
        self.attributes.insert(attributes);
        self
    }

    /// Set the background color.
    #[inline]
    #[must_use]
    pub fn background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    #[must_use]
    pub fn foreground(mut self, color: Color) -> Self {
        self.foreground = color;
        self
    }

    /// Sets [`Attribute::Bold`].
    #[inline]
    #[must_use]
    pub fn bold(mut self) -> Self {
        self.insert(Attribute::Bold);
        self
    }

    /// Sets [`Attribute::Faint`].
    #[inline]
    #[must_use]
    pub fn faint(mut self) -> Self {
        self.insert(Attribute::Faint);
        self
    }

    /// Sets [`Attribute::Italic`].
    #[inline]
    #[must_use]
    pub fn italic(mut self) -> Self {
        self.insert(Attribute::Italic);
        self
    }

    /// Sets [`Attribute::Underline`].
    #[inline]
    #[must_use]
    pub fn underline(mut self) -> Self {
        self.insert(Attribute::Underline);
        self
    }

    /// Sets [`Attribute::Blink`].
    #[inline]
    #[must_use]
    pub fn blink(mut self) -> Self {
        self.insert(Attribute::Blink);
        self
    }

    /// Sets [`Attribute::RapidBlink`].
    #[inline]
    #[must_use]
    pub fn rapid_blink(mut self) -> Self {
        self.insert(Attribute::RapidBlink);
        self
    }

    /// Sets [`Attribute::Inverse`].
    #[inline]
    #[must_use]
    pub fn reverse(mut self) -> Self {
        self.insert(Attribute::Inverse);
        self
    }

    /// Sets [`Attribute::Invisible`].
    #[inline]
    #[must_use]
    pub fn conceal(mut self) -> Self {
        self.insert(Attribute::Invisible);
        self
    }

    /// Sets [`Attribute::Strikethrough`].
    #[inline]
    #[must_use]
    pub fn strikethrough(mut self) -> Self {
        self.insert(Attribute::Strikethrough);
        self
    }

    /// Sets [`Attribute::Frame`].
    #[inline]
    #[must_use]
    pub fn frame(mut self) -> Self {
        self.insert(Attribute::Frame);
        self
    }

    /// Sets [`Attribute::Encircle`].
    #[inline]
    #[must_use]
    pub fn encircle(mut self) -> Self {
        self.insert(Attribute::Encircle);
        self
    }

    /// Sets [`Attribute::Overline`].
    #[inline]
    #[must_use]
    pub fn overline(mut self) -> Self {
        self.insert(Attribute::Overline);
        self
    }

    /// Unsets: [`Attribute::Bold`]
    #[inline]
    #[must_use]
    pub fn no_bold(mut self) -> Self {
        self.remove(Attribute::Bold);
        self
    }

    /// Unsets: [`Attribute::Bold`]
    #[inline]
    #[must_use]
    pub fn normal(mut self) -> Self {
        self.remove(Attribute::Bold | Attribute::Italic);
        self
    }

    /// Sets [`Attribute::NoItalic`].
    ///
    /// Unsets: [`Attribute::Italic`]
    #[inline]
    #[must_use]
    pub fn no_italic(mut self) -> Self {
        self.remove(Attribute::Italic);
        self
    }

    /// Unsets: [`Attribute::Underline`]
    #[inline]
    #[must_use]
    pub fn no_underline(mut self) -> Self {
        self.remove(Attribute::Underline);
        self
    }

    /// Unsets: [`Attribute::Blink`]
    #[inline]
    #[must_use]
    pub fn no_blink(mut self) -> Self {
        self.remove(Attribute::Blink);
        self
    }

    /// Unsets: [`Attribute::Inverse`]
    #[inline]
    #[must_use]
    pub fn no_reverse(mut self) -> Self {
        self.remove(Attribute::Inverse);
        self
    }

    /// Unsets: [`Attribute::Invisible`]
    #[inline]
    #[must_use]
    pub fn no_conceal(mut self) -> Self {
        self.remove(Attribute::Invisible);
        self
    }

    /// Unsets: [`Attribute::Strikethrough`]
    #[inline]
    #[must_use]
    pub fn no_strikethrough(mut self) -> Self {
        self.remove(Attribute::Strikethrough);
        self
    }

    /// Unsets: [`Attribute::Frame`] [`Attribute::Encircle`]
    #[inline]
    #[must_use]
    pub fn no_frame(mut self) -> Self {
        self.remove(Attribute::Frame);
        self
    }

    /// Unsets: [`Attribute::Encircle`]
    #[inline]
    #[must_use]
    pub fn no_encircle(mut self) -> Self {
        self.remove(Attribute::Encircle);
        self
    }

    /// Unsets: [`Attribute::Overline`]
    #[inline]
    #[must_use]
    pub fn no_overline(mut self) -> Self {
        self.remove(Attribute::Overline);
        self
    }

    #[inline]
    #[must_use]
    pub fn difference(self, other: Self) -> Self {
        Self {
            attributes: self.attributes.difference(other.attributes),
            foreground: self.foreground.difference(other.foreground),
            background: self.background.difference(other.background),
        }
    }

    #[inline]
    #[must_use]
    pub fn intersection(self, other: Self) -> Self {
        Self {
            attributes: self.attributes.intersection(other.attributes),
            foreground: self.foreground.intersection(other.foreground),
            background: self.background.intersection(other.background),
        }
    }

    #[inline]
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            attributes: self.attributes.union(other.attributes),
            foreground: self.foreground.union(other.foreground),
            background: self.background.union(other.background),
        }
    }

    #[must_use]
    pub fn is_colored(&self) -> bool {
        self.foreground.is_some() || self.background.is_some()
    }

    /// Returns `true` if the style is none.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self == &Self::None
    }

    /// Returns `true` if no attributes or colors are set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.is_none()
    }

    /// Returns `true` if all attributes and some colors are set.
    #[must_use]
    pub fn is_all(&self) -> bool {
        self.attributes.is_all() && self.foreground.is_some() && self.background.is_some()
    }

    /// Clears the style.
    #[inline]
    pub fn clear(&mut self) {
        *self = Self::None;
    }

    #[inline]
    pub fn reset(&mut self) {
        *self = Self::None;
    }
}

const impl From<Attribute> for Style {
    fn from(value: Attribute) -> Self {
        Self {
            attributes: value,
            ..Self::None
        }
    }
}

const impl From<Style> for Attribute {
    fn from(value: Style) -> Self {
        value.attributes
    }
}

impl BitOr for Style {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        Self {
            attributes: BitOr::bitor(self.attributes, rhs.attributes),
            foreground: BitOr::bitor(self.foreground, rhs.foreground),
            background: BitOr::bitor(self.background, rhs.background),
        }
    }
}

impl BitOrAssign for Style {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        *self = BitOr::bitor(*self, rhs);
    }
}

impl Sub for Style {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            attributes: Sub::sub(self.attributes, rhs.attributes),
            foreground: Sub::sub(self.foreground, rhs.foreground),
            background: Sub::sub(self.background, rhs.background),
        }
    }
}

impl SubAssign for Style {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = Sub::sub(*self, rhs);
    }
}

impl BitAnd for Style {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        Self {
            attributes: BitAnd::bitand(self.attributes, rhs.attributes),
            foreground: BitAnd::bitand(self.foreground, rhs.foreground),
            background: BitAnd::bitand(self.background, rhs.background),
        }
    }
}

impl BitAndAssign for Style {
    #[inline]
    fn bitand_assign(&mut self, rhs: Self) {
        *self = BitAnd::bitand(*self, rhs);
    }
}

const impl BitXor for Style {
    type Output = Self;

    fn bitxor(self, rhs: Self) -> Self::Output {
        self.difference(rhs)
    }
}

const impl BitXorAssign for Style {
    fn bitxor_assign(&mut self, rhs: Self) {
        *self = *self ^ rhs;
    }
}

const impl Not for Style {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self {
            attributes: !self.attributes,
            foreground: self.foreground,
            background: self.background,
        }
    }
}

const impl Default for Style {
    fn default() -> Self {
        Style::None
    }
}

impl Debug for Style {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_none() {
            return f.write_str("Style::None");
        }

        let mut debug = f.debug_tuple("Style");

        if self.attributes.is_some() {
            debug.field(&from_fn(|f| f.write_str(&self.attributes.to_string())));
        }

        if self.is_colored() {
            debug.field(&from_fn(|f| {
                f.debug_set()
                    .entry(&from_fn(|f| {
                        f.write_str("foreground: ")?;
                        write!(f, "{:?}", self.foreground)
                    }))
                    .entry(&from_fn(|f| {
                        f.write_str("background: ")?;
                        write!(f, "{:?}", self.background)
                    }))
                    .finish()
            }));
        }

        debug.finish()
    }
}

#[allow(non_upper_case_globals)]
const impl Maybe for Style {
    const None: Self = Self {
        attributes: Attribute::None,
        foreground: Color::None,
        background: Color::None,
    };

    fn is_none(&self) -> bool {
        self == &Self::None
    }
}