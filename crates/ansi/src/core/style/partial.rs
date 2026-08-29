use crate::{Attribute, Color, Style};
use maybe::Maybe;
use std::fmt::{Debug, Formatter, from_fn};

#[derive_const(Eq, Clone, PartialEq)]
#[derive(Copy, Hash)]
pub struct PartialStyle {
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub attributes: Option<Attribute>,
}

#[allow(non_upper_case_globals)]
const impl PartialStyle {
    pub const None: Self = Self {
        attributes: None,
        foreground: None,
        background: None,
    };

    pub const Reset: Self = Self {
        attributes: Some(Attribute::None),
        foreground: Some(Color::None),
        background: Some(Color::None),
    };

    pub const Bold: Self = Self {
        attributes: Some(Attribute::Bold),
        ..Self::None
    };

    pub const Faint: Self = Self {
        attributes: Some(Attribute::Faint),
        ..Self::None
    };

    pub const Italic: Self = Self {
        attributes: Some(Attribute::Italic),
        ..Self::None
    };

    pub const Underline: Self = Self {
        attributes: Some(Attribute::Underline),
        ..Self::None
    };

    pub const Blink: Self = Self {
        attributes: Some(Attribute::Blink),
        ..Self::None
    };

    pub const RapidBlink: Self = Self {
        attributes: Some(Attribute::RapidBlink),
        ..Self::None
    };

    pub const Reverse: Self = Self {
        attributes: Some(Attribute::Inverse),
        ..Self::None
    };

    pub const Conceal: Self = Self {
        attributes: Some(Attribute::Invisible),
        ..Self::None
    };

    pub const Strikethrough: Self = Self {
        attributes: Some(Attribute::Strikethrough),
        ..Self::None
    };

    pub const Frame: Self = Self {
        attributes: Some(Attribute::Frame),
        ..Self::None
    };

    pub const Encircle: Self = Self {
        attributes: Some(Attribute::Encircle),
        ..Self::None
    };

    pub const Overline: Self = Self {
        attributes: Some(Attribute::Overline),
        ..Self::None
    };

    /// Create an empty partial style (no overrides).
    #[must_use]
    pub fn new() -> Self {
        Self::None
    }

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
            attributes: match (self.attributes, other.attributes) {
                (Some(a), Some(b)) => {
                    let diff = a.difference(b);
                    if diff == Attribute::None {
                        None
                    } else {
                        Some(diff)
                    }
                }
                (Some(a), None) => Some(a),
                _ => None,
            },
            foreground: match (self.foreground, other.foreground) {
                (Some(a), Some(b)) => {
                    let diff = a.difference(b);
                    if diff == Color::None {
                        None
                    } else {
                        Some(diff)
                    }
                }
                (Some(a), None) => Some(a),
                _ => None,
            },
            background: match (self.background, other.background) {
                (Some(a), Some(b)) => {
                    let diff = a.difference(b);
                    if diff == Color::None {
                        None
                    } else {
                        Some(diff)
                    }
                }
                (Some(a), None) => Some(a),
                _ => None,
            },
        }
    }

    #[inline]
    #[must_use]
    pub fn intersection(self, other: Self) -> Self {
        Self {
            attributes: match (self.attributes, other.attributes) {
                (Some(a), Some(b)) => {
                    let inter = a.intersection(b);
                    if inter == Attribute::None {
                        None
                    } else {
                        Some(inter)
                    }
                }
                _ => None,
            },
            foreground: match (self.foreground, other.foreground) {
                (Some(a), Some(b)) => {
                    let inter = a.intersection(b);
                    if inter == Color::None {
                        None
                    } else {
                        Some(inter)
                    }
                }
                _ => None,
            },
            background: match (self.background, other.background) {
                (Some(a), Some(b)) => {
                    let inter = a.intersection(b);
                    if inter == Color::None {
                        None
                    } else {
                        Some(inter)
                    }
                }
                _ => None,
            },
        }
    }

    #[inline]
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            attributes: match (self.attributes, other.attributes) {
                (Some(a), Some(b)) => {
                    let union = a.union(b);
                    if union == Attribute::None {
                        None
                    } else {
                        Some(union)
                    }
                }
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                _ => None,
            },
            foreground: match (self.foreground, other.foreground) {
                (Some(a), Some(b)) => {
                    let uni = a.union(b);
                    if uni == Color::None { None } else { Some(uni) }
                }
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                _ => None,
            },
            background: match (self.background, other.background) {
                (Some(a), Some(b)) => {
                    let uni = a.union(b);
                    if uni == Color::None { None } else { Some(uni) }
                }
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                _ => None,
            },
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
    /// Returns `true` if the style is none.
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

    #[inline]
    pub fn reset(&mut self) {
        *self = Self::None;
    }

    /// Apply this partial style to a `Style`, returning a new `Style` with
    /// the overrides applied. Fields that are `None` in `self` retain their
    /// original values from `style`.
    #[must_use]
    pub fn apply(self, style: Style) -> Style {
        Style {
            foreground: self.foreground.unwrap_or(style.foreground),
            background: self.background.unwrap_or(style.background),
            attributes: self.attributes.unwrap_or(style.attributes),
        }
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

// Convenience: allow applying a PartialStyle directly to a Style using the `|` operator
// or by calling `style.with_partial(partial)`.
impl Style {
    /// Apply a `PartialStyle` to this style, consuming both and returning the merged result.
    #[must_use]
    pub fn with_partial(self, partial: PartialStyle) -> Self {
        partial.apply(self)
    }
}

// BitOr combination: merge two partial styles, where `rhs` takes precedence over `self`
// (i.e., if both have a field set, the value from `rhs` is used).
impl std::ops::BitOr for PartialStyle {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self {
            foreground: rhs.foreground.or(self.foreground),
            background: rhs.background.or(self.background),
            attributes: rhs.attributes.or(self.attributes),
        }
    }
}

impl std::ops::BitOrAssign for PartialStyle {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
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
            return f.write_str("Style::None");
        }

        let mut debug = f.debug_tuple("Style");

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
