use crate::{Border, FontStyle, FontWeight, TextDecoration};
use ansi::{Attribute, Color};
use geometry::{Point, Rect};
use number::Zero;

#[derive(Debug, Clone, Copy)]
pub struct PainterState {
    pub clip: Rect,
    pub origin: Point,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub attributes: Option<Attribute>,
    pub border: Option<Border>,
}

impl Default for PainterState {
    fn default() -> Self {
        Self {
            clip: Rect::ZERO,
            origin: Point::ZERO,
            foreground: None,
            background: None,
            attributes: None,
            border: None,
        }
    }
}

impl PainterState {
    pub fn new(origin: Point, clip: Rect) -> Self {
        Self {
            clip,
            origin,
            ..Default::default()
        }
    }

    pub fn style(&self) -> Option<ansi::Style> {
        if self.attributes.is_none() && self.foreground.is_none() && self.background.is_none() {
            return None;
        }
        Some(ansi::Style {
            attributes: self.attributes.unwrap_or_default(),
            foreground: self.foreground.unwrap_or(Color::None),
            background: self.background.unwrap_or(Color::None),
        })
    }

    /// Set the text decoration (underline, strikethrough, etc.) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `decoration` – A `TextDecoration` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn text_decoration(&mut self, decoration: impl Into<Option<TextDecoration>>) -> &mut Self {
        let attributes = self.attributes.get_or_insert_default();

        match decoration.into() {
            Some(decoration) => match decoration {
                TextDecoration::None => {
                    attributes.remove(Attribute::Underline | Attribute::Strikethrough)
                }
                TextDecoration::Underline => attributes.insert(Attribute::Underline),
                TextDecoration::Strikethrough => attributes.insert(Attribute::Strikethrough),
            },
            None => attributes.remove(Attribute::Underline | Attribute::Strikethrough),
        };

        self
    }

    /// Set the font style (normal / italic / oblique) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `style` – A `FontStyle` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn font_style(&mut self, style: impl Into<Option<FontStyle>>) -> &mut Self {
        let attributes = self.attributes.get_or_insert_default();
        match style.into() {
            Some(style) => match style {
                FontStyle::Normal => attributes.remove(Attribute::Italic),
                FontStyle::Italic => attributes.insert(Attribute::Italic),
            },
            None => attributes.remove(Attribute::Italic),
        };
        self
    }

    /// Set the font weight (thin / normal / bold / etc.) for subsequent text.
    ///
    /// # Arguments
    ///
    /// * `weight` – A `FontWeight` value, or `None` to reset.
    ///
    /// # Returns
    ///
    /// A mutable reference to `self` for chaining.
    fn font_weight(&mut self, weight: impl Into<Option<FontWeight>>) -> &mut Self {
        let attributes = self.attributes.get_or_insert_default();
        match weight.into() {
            Some(weight) => match weight {
                FontWeight::Normal => attributes.remove(Attribute::Bold),
                FontWeight::Bold => attributes.insert(Attribute::Bold),
            },
            None => attributes.remove(Attribute::Bold),
        };

        self
    }
}
