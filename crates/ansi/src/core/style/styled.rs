use crate::{Attribute, Color, Style};

pub const trait Styled: Sized {
    /// Returns a mutable reference to the style.
    fn as_style(&self) -> Style;

    /// Returns a mutable reference to the style.
    fn as_mut_style(&mut self) -> &mut Style;

    fn set(&mut self, attribute: Attribute) -> &mut Self {
        self.as_mut_style().insert(attribute);
        self
    }

    fn unset(&mut self, attribute: Attribute) -> &mut Self {
        self.as_mut_style().remove(attribute);
        self
    }

    fn clone_from(&mut self, style: Style) -> &mut Self {
        *self.as_mut_style() = style;
        self
    }

    fn styled(mut self, style: Style) -> Self {
        *self.as_mut_style() = style;
        self
    }

    fn with(mut self, attribute: Attribute) -> Self {
        self.as_mut_style().insert(attribute);
        self
    }

    fn without(mut self, attribute: Attribute) -> Self {
        self.as_mut_style().remove(attribute);
        self
    }

    fn foreground(mut self, color: impl [const] Into<Color>) -> Self {
        self.as_mut_style().foreground = color.into();
        self
    }
    fn no_foreground(mut self) -> Self {
        self.as_mut_style().foreground = Color::None;
        self
    }
    fn background(mut self, color: impl [const] Into<Color>) -> Self {
        self.as_mut_style().background = color.into();
        self
    }
    fn no_background(mut self) -> Self {
        self.as_mut_style().background = Color::None;
        self
    }

    fn bold(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Bold);
        self
    }
    fn faint(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Faint);
        self
    }
    fn underline(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Underline);
        self
    }
    fn blink(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Blink);
        self
    }
    fn rapid_blink(mut self) -> Self {
        self.as_mut_style().insert(Attribute::RapidBlink);
        self
    }
    fn inverse(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Inverse);
        self
    }
    fn invisible(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Invisible);
        self
    }
    fn strikethrough(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Strikethrough);
        self
    }
    fn underline_double(mut self) -> Self {
        self.as_mut_style().insert(Attribute::UnderlineDouble);
        self
    }
    fn underline_curly(mut self) -> Self {
        self.as_mut_style().insert(Attribute::UnderlineCurly);
        self
    }
    fn frame(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Frame);
        self
    }
    fn encircle(mut self) -> Self {
        self.as_mut_style().insert(Attribute::Encircle);
        self
    }

    /// Unsets: [`Attribute::Bold`]
    #[inline]
    fn no_bold(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Bold);
        self
    }

    /// Unsets: [`Attribute::Bold`]
    #[inline]
    fn normal(mut self) -> Self {
        self.as_mut_style()
            .remove(Attribute::Bold | Attribute::Italic);
        self
    }

    /// Sets [`Attribute::NoItalic`].
    ///
    /// Unsets: [`Attribute::Italic`]
    #[inline]
    fn no_italic(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Italic);
        self
    }

    /// Unsets: [`Attribute::Underline`]
    #[inline]
    fn no_underline(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Underline);
        self
    }

    /// Unsets: [`Attribute::Blink`]
    #[inline]
    fn no_blink(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Blink);
        self
    }

    /// Unsets: [`Attribute::Inverse`]
    #[inline]
    fn no_reverse(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Inverse);
        self
    }

    /// Unsets: [`Attribute::Invisible`]
    #[inline]
    fn no_conceal(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Invisible);
        self
    }

    /// Unsets: [`Attribute::Strikethrough`]
    #[inline]
    fn no_strikethrough(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Strikethrough);
        self
    }

    /// Unsets: [`Attribute::Frame`] [`Attribute::Encircle`]
    #[inline]
    fn no_frame(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Frame);
        self
    }

    /// Unsets: [`Attribute::Encircle`]
    #[inline]
    fn no_encircle(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Encircle);
        self
    }

    /// Unsets: [`Attribute::Overline`]
    #[inline]
    fn no_overline(mut self) -> Self {
        self.as_mut_style().remove(Attribute::Overline);
        self
    }

    fn reset(mut self) -> Self {
        self.as_mut_style().reset();
        self
    }
}
