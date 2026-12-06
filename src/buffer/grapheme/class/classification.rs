use crate::{Category, Class, Grapheme, GraphemeError};

pub const trait Classification {
    /// Represents the [`Class`] of [`Self`].
    ///
    /// This is a single value encoding [`Category`] and [`display_width`](Self::display_width).
    fn class(&self) -> Class {
        Class::new(self.display_width(), self.category())
    }

    /// Represents the [`Category`] of [`Self`].
    fn category(&self) -> Category;

    /// Returns the visual width of [`Self`] in cells (`0..=2`).
    fn display_width(&self) -> u8;

    /// Returns the occupied width of [`Self`] in cells (`1..=2`).
    fn column_width(&self) -> u8 {
        self.display_width().max(1)
    }
    /// `true` when glyphs of this class paint nothing.
    #[inline]
    #[must_use]
    fn is_emoji(&self) -> bool {
        self.category() == Category::Emoji
    }
    /// `true` when this is the trailing cell of a width-2 grapheme.
    #[inline]
    #[must_use]
    fn is_continuation(&self) -> bool {
        self.category().is_continuation()
    }

    /// `true` when the grapheme is whitespace.
    #[inline]
    #[must_use]
    fn is_whitespace(&self) -> bool {
        self.category().is_whitespace()
    }

    /// `true` when the grapheme is a control character.
    #[inline]
    #[must_use]
    fn is_control(&self) -> bool {
        self.category().is_control()
    }

    /// `true` when the grapheme is blank.
    #[inline]
    #[must_use]
    fn is_blank(&self) -> bool {
        self.category().is_blank()
    }
}

const impl Classification for u8 {
    fn class(&self) -> Class {
        Class::from(*self)
    }
    fn category(&self) -> Category {
        Category::from(*self)
    }
    fn display_width(&self) -> u8 {
        self.class().width()
    }
}

impl Classification for char {
    fn class(&self) -> Class {
        Class::from(*self)
    }
    fn category(&self) -> Category {
        Category::from(*self)
    }
    fn display_width(&self) -> u8 {
        self.class().width()
    }
}

impl Classification for str {
    fn class(&self) -> Class {
        Class::from(self)
    }
    fn category(&self) -> Category {
        Category::from(self)
    }
    fn display_width(&self) -> u8 {
        self.class().width()
    }
}

const impl Classification for Grapheme {
    fn class(&self) -> Class {
        Class::from(*self)
    }

    fn category(&self) -> Category {
        Category::from(*self)
    }
    fn display_width(&self) -> u8 {
        ((self.inner() >> Self::WIDTH_SHIFT) & Self::WIDTH_MASK) as u8
    }
}

const impl Classification for Option<Grapheme> {
    fn class(&self) -> Class {
        self.as_ref()
            .map(Classification::class)
            .unwrap_or(Class::EMPTY)
    }
    fn category(&self) -> Category {
        self.as_ref()
            .map(Classification::category)
            .unwrap_or(Category::Whitespace)
    }
    fn display_width(&self) -> u8 {
        self.as_ref()
            .map(Classification::display_width)
            .unwrap_or(0)
    }
}

const impl Classification for Result<Grapheme, GraphemeError> {
    fn class(&self) -> Class {
        self.as_ref()
            .map(Classification::class)
            .unwrap_or(Class::EMPTY)
    }
    fn category(&self) -> Category {
        self.as_ref()
            .map(Classification::category)
            .unwrap_or(Category::Whitespace)
    }
    fn display_width(&self) -> u8 {
        self.as_ref()
            .map(Classification::display_width)
            .unwrap_or(0)
    }
}

const impl<C: [const] Classification + ?Sized> Classification for &C {
    fn class(&self) -> Class {
        Classification::class(*self)
    }

    fn category(&self) -> Category {
        Classification::category(*self)
    }

    fn display_width(&self) -> u8 {
        Classification::display_width(*self)
    }
}
