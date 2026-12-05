use crate::{Attribute, Color, PartialStyle, Style};
use std::marker::Destruct;
use std::ops::BitOrAssign;

/// A type that carries a full [`Style`] and offers builder methods to read and
/// mutate it.
pub const trait Styled: Sized {
    /// Returns the full style.
    fn style(&self) -> &Style;

    /// Returns a mutable reference to the style.
    fn style_mut(&mut self) -> &mut Style;

    /// Updates this style with a partial style.
    fn union(&mut self, style: impl [const] Styled + [const] Destruct) -> &mut Self {
        self.style_mut().bitor_assign(*style.style());
        self
    }

    /// Updates this style with a partial style.
    fn update(
        &mut self,
        partial_style: impl [const] PartialStyled + [const] Destruct,
    ) -> &mut Self {
        self.style_mut()
            .bitor_assign(*partial_style.partial_style());
        self
    }

    /// Updates this style with a partial style.
    fn updated(
        &mut self,
        partial_style: impl [const] PartialStyled + [const] Destruct,
    ) -> &mut Self {
        self.update(partial_style);
        self
    }

    /// Inserts `attribute` into the style.
    #[inline]
    fn insert(&mut self, attribute: Attribute) -> &mut Self {
        self.style_mut().insert(attribute);
        self
    }

    /// Removes `attribute` from the style.
    #[inline]
    fn remove(&mut self, attribute: Attribute) -> &mut Self {
        self.style_mut().remove(attribute);
        self
    }

    /// Sets `attribute`, returning the styled value.
    #[inline]
    fn and(mut self, attribute: Attribute) -> Self {
        self.style_mut().insert(attribute);
        self
    }

    /// Unsets `attribute`, returning the styled value.
    #[inline]
    fn no(mut self, attribute: Attribute) -> Self {
        self.style_mut().remove(attribute);
        self
    }

    /// Overwrites the style with `style`.
    #[inline]
    fn clone_from(&mut self, style: Style) -> &mut Self {
        *self.style_mut() = style;
        self
    }

    /// Overwrites the style with `style`, returning the styled value.
    #[inline]
    fn cloned_from(mut self, style: Style) -> Self {
        self.clone_from(style);
        self
    }

    /// Clears all attributes and colors, returning the styled value.
    #[inline]
    fn reset(mut self) -> Self {
        self.style_mut().clear();
        self
    }

    /// Sets the foreground color to `color`.
    #[inline]
    fn foreground(mut self, color: impl [const] Into<Color>) -> Self {
        self.style_mut().foreground = color.into();
        self
    }

    /// Unsets the foreground color.
    #[inline]
    fn no_foreground(mut self) -> Self {
        self.style_mut().foreground = Color::None;
        self
    }

    /// Sets the background color to `color`.
    #[inline]
    fn background(mut self, color: impl [const] Into<Color>) -> Self {
        self.style_mut().background = color.into();
        self
    }

    /// Unsets the background color.
    #[inline]
    fn no_background(mut self) -> Self {
        self.style_mut().background = Color::None;
        self
    }

    /// Sets [`Attribute::Bold`].
    #[inline]
    fn bold(mut self) -> Self {
        self.style_mut().insert(Attribute::Bold);
        self
    }
    /// Sets [`Attribute::Faint`].
    #[inline]
    fn faint(mut self) -> Self {
        self.style_mut().insert(Attribute::Faint);
        self
    }
    /// Sets [`Attribute::Underline`].
    #[inline]
    fn underline(mut self) -> Self {
        self.style_mut().insert(Attribute::Underline);
        self
    }
    /// Sets [`Attribute::Blink`].
    #[inline]
    fn blink(mut self) -> Self {
        self.style_mut().insert(Attribute::Blink);
        self
    }
    /// Sets [`Attribute::RapidBlink`].
    #[inline]
    fn rapid_blink(mut self) -> Self {
        self.style_mut().insert(Attribute::RapidBlink);
        self
    }
    /// Sets [`Attribute::Inverse`].
    #[inline]
    fn inverse(mut self) -> Self {
        self.style_mut().insert(Attribute::Inverse);
        self
    }
    /// Sets [`Attribute::Invisible`].
    #[inline]
    fn invisible(mut self) -> Self {
        self.style_mut().insert(Attribute::Invisible);
        self
    }
    /// Sets [`Attribute::Strikethrough`].
    #[inline]
    fn strikethrough(mut self) -> Self {
        self.style_mut().insert(Attribute::Strikethrough);
        self
    }
    /// Sets [`Attribute::UnderlineDouble`].
    #[inline]
    fn underline_double(mut self) -> Self {
        self.style_mut().insert(Attribute::UnderlineDouble);
        self
    }
    /// Sets [`Attribute::Frame`].
    #[inline]
    fn frame(mut self) -> Self {
        self.style_mut().insert(Attribute::Frame);
        self
    }
    /// Sets [`Attribute::Encircle`].
    #[inline]
    fn encircle(mut self) -> Self {
        self.style_mut().insert(Attribute::Encircle);
        self
    }

    /// Unsets: [`Attribute::Bold`]
    #[inline]
    fn no_bold(mut self) -> Self {
        self.style_mut().remove(Attribute::Bold);
        self
    }

    /// Unsets: [`Attribute::Bold`] and [`Attribute::Italic`].
    #[inline]
    fn normal(mut self) -> Self {
        self.style_mut().remove(Attribute::Bold | Attribute::Italic);
        self
    }

    /// Unsets: [`Attribute::Italic`]
    #[inline]
    fn no_italic(mut self) -> Self {
        self.style_mut().remove(Attribute::Italic);
        self
    }

    /// Unsets: [`Attribute::Underline`]
    #[inline]
    fn no_underline(mut self) -> Self {
        self.style_mut().remove(Attribute::Underline);
        self
    }

    /// Unsets: [`Attribute::Blink`]
    #[inline]
    fn no_blink(mut self) -> Self {
        self.style_mut().remove(Attribute::Blink);
        self
    }

    /// Unsets: [`Attribute::Inverse`]
    #[inline]
    fn no_reverse(mut self) -> Self {
        self.style_mut().remove(Attribute::Inverse);
        self
    }

    /// Unsets: [`Attribute::Invisible`]
    #[inline]
    fn no_conceal(mut self) -> Self {
        self.style_mut().remove(Attribute::Invisible);
        self
    }

    /// Unsets: [`Attribute::Strikethrough`]
    #[inline]
    fn no_strikethrough(mut self) -> Self {
        self.style_mut().remove(Attribute::Strikethrough);
        self
    }

    /// Unsets: [`Attribute::Frame`]
    #[inline]
    fn no_frame(mut self) -> Self {
        self.style_mut().remove(Attribute::Frame);
        self
    }

    /// Unsets: [`Attribute::Encircle`]
    #[inline]
    fn no_encircle(mut self) -> Self {
        self.style_mut().remove(Attribute::Encircle);
        self
    }

    /// Unsets: [`Attribute::Overline`]
    #[inline]
    fn no_overline(mut self) -> Self {
        self.style_mut().remove(Attribute::Overline);
        self
    }
}

/// A type that carries a [`PartialStyle`] and offers builder methods to read
/// and mutate it.
pub const trait PartialStyled: Sized {
    /// Returns the partial style.
    fn partial_style(&self) -> &PartialStyle;

    /// Returns a mutable reference to the partial style.
    fn partial_style_mut(&mut self) -> &mut PartialStyle;

    /// Inserts `attribute` into the style.
    #[inline]
    fn insert(&mut self, attribute: Attribute) -> &mut Self {
        self.partial_style_mut().insert(attribute);
        self
    }

    /// Removes `attribute` from the style.
    #[inline]
    fn remove(&mut self, attribute: Attribute) -> &mut Self {
        self.partial_style_mut().remove(attribute);
        self
    }

    /// Sets `attribute`, returning the styled value.
    #[inline]
    fn and(mut self, attribute: Attribute) -> Self {
        self.insert(attribute);
        self
    }

    /// Unsets `attribute`, returning the styled value.
    #[inline]
    fn no(mut self, attribute: Attribute) -> Self {
        self.remove(attribute);
        self
    }

    /// Overwrites the style with `style`.
    #[inline]
    fn clone_from(&mut self, style: PartialStyle) -> &mut Self {
        *self.partial_style_mut() = style;
        self
    }

    /// Overwrites the style with `style`, returning the styled value.
    #[inline]
    fn cloned_from(mut self, style: PartialStyle) -> Self {
        *self.partial_style_mut() = style;
        self
    }

    /// Removes any set attributes and colors.
    #[inline]
    fn none(mut self) -> Self {
        self.partial_style_mut().clear();
        self
    }

    /// Sets attributes and colors to default.
    #[inline]
    fn reset(mut self) -> Self {
        self.partial_style_mut().reset();
        self
    }

    /// Sets the foreground color to `color`.
    #[inline]
    fn foreground(mut self, color: impl [const] Into<Option<Color>>) -> Self {
        self.partial_style_mut().foreground = color.into();
        self
    }
    /// Sets the foreground override to the default color (`Color::None`).
    #[inline]
    fn reset_foreground(mut self) -> Self {
        self.foreground(Color::None)
    }
    /// Unsets the foreground color.
    #[inline]
    fn no_foreground(mut self) -> Self {
        self.foreground(None)
    }
    /// Sets the background color to `color`.
    #[inline]
    fn background(mut self, color: impl [const] Into<Option<Color>>) -> Self {
        self.partial_style_mut().background = color.into();
        self
    }
    /// Sets the background override to the default color (`Color::None`).
    #[inline]
    fn reset_background(mut self) -> Self {
        self.background(Color::None)
    }
    /// Unsets the background color.
    #[inline]
    fn no_background(mut self) -> Self {
        self.background(None)
    }

    /// Sets the attribute override to `Attribute::None`.
    #[inline]
    fn reset_attributes(mut self) -> Self {
        self.partial_style_mut().attributes = Some(Attribute::None);
        self
    }

    /// Unsets the attribute override.
    #[inline]
    fn no_attributes(mut self) -> Self {
        self.partial_style_mut().attributes = None;
        self
    }

    /// Sets [`Attribute::Bold`].
    #[inline]
    fn bold(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Bold);
        self
    }
    /// Sets [`Attribute::Faint`].
    #[inline]
    fn faint(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Faint);
        self
    }
    /// Sets [`Attribute::Underline`].
    #[inline]
    fn underline(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Underline);
        self
    }
    /// Sets [`Attribute::Blink`].
    #[inline]
    fn blink(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Blink);
        self
    }
    /// Sets [`Attribute::RapidBlink`].
    #[inline]
    fn rapid_blink(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::RapidBlink);
        self
    }
    /// Sets [`Attribute::Inverse`].
    #[inline]
    fn inverse(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Inverse);
        self
    }
    /// Sets [`Attribute::Invisible`].
    #[inline]
    fn invisible(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Invisible);
        self
    }
    /// Sets [`Attribute::Strikethrough`].
    #[inline]
    fn strikethrough(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Strikethrough);
        self
    }
    /// Sets [`Attribute::UnderlineDouble`].
    #[inline]
    fn underline_double(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::UnderlineDouble);
        self
    }
    /// Sets [`Attribute::Frame`].
    #[inline]
    fn frame(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Frame);
        self
    }
    /// Sets [`Attribute::Encircle`].
    #[inline]
    fn encircle(mut self) -> Self {
        self.partial_style_mut().insert(Attribute::Encircle);
        self
    }

    /// Unsets: [`Attribute::Bold`]
    #[inline]
    fn no_bold(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Bold);
        self
    }

    /// Unsets: [`Attribute::Bold`] and [`Attribute::Italic`].
    #[inline]
    fn normal(mut self) -> Self {
        self.partial_style_mut()
            .remove(Attribute::Bold | Attribute::Italic);
        self
    }

    /// Unsets: [`Attribute::Italic`]
    #[inline]
    fn no_italic(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Italic);
        self
    }

    /// Unsets: [`Attribute::Underline`]
    #[inline]
    fn no_underline(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Underline);
        self
    }

    /// Unsets: [`Attribute::Blink`]
    #[inline]
    fn no_blink(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Blink);
        self
    }

    /// Unsets: [`Attribute::Inverse`]
    #[inline]
    fn no_reverse(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Inverse);
        self
    }

    /// Unsets: [`Attribute::Invisible`]
    #[inline]
    fn no_conceal(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Invisible);
        self
    }

    /// Unsets: [`Attribute::Strikethrough`]
    #[inline]
    fn no_strikethrough(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Strikethrough);
        self
    }

    /// Unsets: [`Attribute::Frame`]
    #[inline]
    fn no_frame(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Frame);
        self
    }

    /// Unsets: [`Attribute::Encircle`]
    #[inline]
    fn no_encircle(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Encircle);
        self
    }

    /// Unsets: [`Attribute::Overline`]
    #[inline]
    fn no_overline(mut self) -> Self {
        self.partial_style_mut().remove(Attribute::Overline);
        self
    }
}
