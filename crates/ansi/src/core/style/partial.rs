use crate::{Attribute, Color, Style};
use maybe::Maybe;
use std::fmt::{Debug, Formatter, from_fn};
use std::ops::{BitOr, BitOrAssign};

/// A style with only the parts you want to change.
///
/// Each field is `None` (leave the target unchanged) or `Some` (override it).
/// Layer one onto a [`Style`] with `|`; `Style | PartialStyle` fills in only
/// the fields the partial has set.
#[derive_const(Eq, Clone, PartialEq)]
#[derive(Copy, Hash)]
pub struct PartialStyle {
    /// The foreground color, if overriding it.
    pub foreground: Option<Color>,
    /// The background color, if overriding it.
    pub background: Option<Color>,
    /// The character attributes, if overriding them.
    pub attributes: Option<Attribute>,
}

#[allow(non_upper_case_globals)]
const impl PartialStyle {
    /// An empty partial style (no overrides).
    pub const None: Self = Self {
        attributes: None,
        foreground: None,
        background: None,
    };

    /// A partial style that explicitly resets everything to the defaults
    /// (no attributes, no colors).
    pub const Reset: Self = Self {
        attributes: Some(Attribute::None),
        foreground: Some(Color::None),
        background: Some(Color::None),
    };

    /// A partial style that sets only [`Attribute::Bold`].
    pub const Bold: Self = Self {
        attributes: Some(Attribute::Bold),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Faint`].
    pub const Faint: Self = Self {
        attributes: Some(Attribute::Faint),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Italic`].
    pub const Italic: Self = Self {
        attributes: Some(Attribute::Italic),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Underline`].
    pub const Underline: Self = Self {
        attributes: Some(Attribute::Underline),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Blink`].
    pub const Blink: Self = Self {
        attributes: Some(Attribute::Blink),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::RapidBlink`].
    pub const RapidBlink: Self = Self {
        attributes: Some(Attribute::RapidBlink),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Inverse`].
    pub const Reverse: Self = Self {
        attributes: Some(Attribute::Inverse),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Invisible`].
    pub const Conceal: Self = Self {
        attributes: Some(Attribute::Invisible),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Strikethrough`].
    pub const Strikethrough: Self = Self {
        attributes: Some(Attribute::Strikethrough),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Frame`].
    pub const Frame: Self = Self {
        attributes: Some(Attribute::Frame),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Encircle`].
    pub const Encircle: Self = Self {
        attributes: Some(Attribute::Encircle),
        ..Self::None
    };

    /// A partial style that sets only [`Attribute::Overline`].
    pub const Overline: Self = Self {
        attributes: Some(Attribute::Overline),
        ..Self::None
    };

    /// Create an empty partial style (no overrides).
    #[must_use]
    pub fn new() -> Self {
        Self::None
    }

    /// A partial style that sets only `attribute`, and no colors.
    #[must_use]
    pub fn from_attribute(attribute: Attribute) -> Self {
        Self {
            attributes: Some(attribute),
            foreground: None,
            background: None,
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
        match self.attributes {
            Some(attributes) => attributes.contains(attribute),
            None => false,
        }
    }

    /// Insert attribute flags.
    pub fn insert(&mut self, attribute: Attribute) {
        match self.attributes.as_mut() {
            Some(attributes) => attributes.insert(attribute),
            None => self.attributes = Some(attribute),
        };
    }

    /// Remove attribute flags.
    #[inline]
    pub fn remove(&mut self, attribute: Attribute) {
        match self.attributes.as_mut() {
            Some(attributes) => attributes.remove(attribute),
            None => (),
        };
    }

    /// Set the foreground color.
    #[must_use]
    pub fn foreground(mut self, color: impl [const] Into<Option<Color>>) -> Self {
        self.foreground = color.into();
        self
    }

    /// Set the background color.
    #[must_use]
    pub fn background(mut self, color: impl [const] Into<Option<Color>>) -> Self {
        self.background = color.into();
        self
    }

    /// Set the attribute.
    #[must_use]
    pub fn attributes(mut self, attributes: impl [const] Into<Option<Attribute>>) -> Self {
        self.attributes = attributes.into();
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

    /// Unsets: [`Attribute::Bold`] and [`Attribute::Italic`].
    #[inline]
    #[must_use]
    pub fn normal(mut self) -> Self {
        self.remove(Attribute::Bold | Attribute::Italic);
        self
    }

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

    /// Unsets: [`Attribute::Frame`]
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

    /// Combines both partials; where both set a part, `other`'s wins.
    #[inline]
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            attributes: other.attributes.or(self.attributes),
            foreground: other.foreground.or(self.foreground),
            background: other.background.or(self.background),
        }
    }

    /// Returns `true` if a foreground or background color is set.
    #[must_use]
    pub fn is_colored(&self) -> bool {
        self.foreground.is_some() || self.background.is_some()
    }

    /// Returns `true` if the style is none.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self == &Self::None
    }
    /// Returns `true` if any part of the style is set.
    #[must_use]
    pub fn is_some(&self) -> bool {
        !self.is_none()
    }

    /// Returns `true` if no attributes or colors are set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.is_none()
    }

    /// Returns `true` if all attributes and some colors are set.
    #[must_use]
    pub fn is_all(&self) -> bool {
        self.attributes.is_some() && self.foreground.is_some() && self.background.is_some()
    }

    /// Clears the style.
    #[inline]
    pub fn clear(&mut self) {
        *self = Self::None;
    }

    /// Sets attributes and colors to default.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::Reset;
    }
}

const impl Default for PartialStyle {
    fn default() -> Self {
        Self {
            foreground: None,
            background: None,
            attributes: None,
        }
    }
}

const impl BitOr for PartialStyle {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

const impl BitOrAssign for PartialStyle {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.bitor(rhs);
    }
}

const impl From<Style> for PartialStyle {
    fn from(value: Style) -> Self {
        PartialStyle {
            attributes: Some(value.attributes),
            foreground: Some(value.foreground),
            background: Some(value.background),
        }
    }
}
const impl From<Option<Style>> for PartialStyle {
    fn from(value: Option<Style>) -> Self {
        match value {
            Some(style) => PartialStyle::from(style),
            None => PartialStyle::None,
        }
    }
}
const impl From<PartialStyle> for Option<Style> {
    fn from(value: PartialStyle) -> Self {
        if value.is_some() {
            Some(Style::from(value))
        } else {
            None
        }
    }
}
const impl From<PartialStyle> for Style {
    fn from(value: PartialStyle) -> Self {
        if value.is_none() {
            return Style::None;
        }

        Style {
            attributes: value.attributes.unwrap_or(Attribute::None),
            foreground: value.foreground.unwrap_or(Color::None),
            background: value.background.unwrap_or(Color::None),
        }
    }
}

impl Debug for PartialStyle {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.is_none() {
            return f.write_str("PartialStyle::None");
        }

        let mut debug = f.debug_tuple("PartialStyle");

        if let Some(attributes) = self.attributes
            && attributes.is_some()
        {
            debug.field(&from_fn(|f| f.write_str(&attributes.to_string())));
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
