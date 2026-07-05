use crate::{Attribute, Color, Style};

pub const trait Styled: Sized {
    /// Returns a mutable reference to the style.
    fn style(&self) -> Style;

    /// Returns a mutable reference to the style.
    fn style_mut(&mut self) -> &mut Style;
    
    fn replaced(mut self, style: Style) -> Self {
        *self.style_mut() = style;
        self
    }
    
    fn replace(&mut self, style: Style) -> &mut Self {
        *self.style_mut() = style;
        self
    }
    
    fn with(mut self, attribute: Attribute) -> Self {
        self.style_mut().insert(attribute);
        self
    }

    fn without(mut self, attribute: Attribute) -> Self {
        self.style_mut().remove(attribute);
        self
    }
    
    fn set(&mut self, attribute: Attribute) -> &mut Self {
        self.style_mut().insert(attribute);
        self
    }
    
    fn unset(&mut self, attribute: Attribute) -> &mut Self {
        self.style_mut().remove(attribute);
        self
    }
    
    fn foreground(mut self, color: impl [const] Into<Color>) -> Self {
        self.style_mut().foreground = color.into();
        self
    }
    fn no_foreground(mut self) -> Self {
        self.style_mut().foreground = Color::None;
        self
    }
    fn background(mut self, color: impl [const] Into<Color>) -> Self {
        self.style_mut().background = color.into();
        self
    }
    fn no_background(mut self) -> Self {
        self.style_mut().background = Color::None;
        self
    }

    fn bold(mut self) -> Self {
        self.style_mut().insert(Attribute::Bold);
        self
    }
    fn faint(mut self) -> Self {
        self.style_mut().insert(Attribute::Faint);
        self
    }
    fn underline(mut self) -> Self {
        self.style_mut().insert(Attribute::Underline);
        self
    }
    fn blink(mut self) -> Self {
        self.style_mut().insert(Attribute::Blink);
        self
    }
    fn rapid_blink(mut self) -> Self {
        self.style_mut().insert(Attribute::RapidBlink);
        self
    }
    fn inverse(mut self) -> Self {
        self.style_mut().insert(Attribute::Inverse);
        self
    }
    fn invisible(mut self) -> Self {
        self.style_mut().insert(Attribute::Invisible);
        self
    }
    fn strikethrough(mut self) -> Self {
        self.style_mut().insert(Attribute::Strikethrough);
        self
    }
    fn underline_double(mut self) -> Self {
        self.style_mut().insert(Attribute::UnderlineDouble);
        self
    }
    fn underline_curly(mut self) -> Self {
        self.style_mut().insert(Attribute::UnderlineCurly);
        self
    }
    fn frame(mut self) -> Self {
        self.style_mut().insert(Attribute::Frame);
        self
    }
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

    /// Unsets: [`Attribute::Bold`]
    #[inline]
    fn normal(mut self) -> Self {
        self.style_mut().remove(Attribute::Bold | Attribute::Italic);
        self
    }

    /// Sets [`Attribute::NoItalic`].
    ///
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

    /// Unsets: [`Attribute::Frame`] [`Attribute::Encircle`]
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

    fn reset(mut self) -> Self {
        self.style_mut().reset();
        self
    }
}
