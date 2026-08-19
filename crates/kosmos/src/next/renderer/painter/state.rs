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

    pub fn text_decoration(&self) -> Option<TextDecoration> {
        todo!()
    }
    pub fn font_style(&self) -> Option<FontStyle> {
        todo!()
    }
    pub fn font_weight(&self) -> Option<FontWeight> {
        todo!()
    }
}
