use crate::drawing::DrawingContext;
use crate::{
    Border, Buffer, Cells, DrawingContextError, DrawingContextState, FontStyle, FontWeight,
    Grapheme, Graphemes, Layout, TextDecoration,
};
use ansi::{Attribute, Color, Style};
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size, Translate};
use maybe::Maybe;
use smallvec::SmallVec;
use std::io;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// 2D drawing context for terminal buffers.
///
/// Modeled after HTML Canvas — mutable "current state" with a save/restore
/// stack. All coordinates are relative to `origin`; all draws are clipped
/// to the current clip rect.
#[derive(Debug)]
pub struct BufferDrawingContext<'a> {
    buffer: &'a mut Buffer,
    arena: &'a mut Graphemes,
    glyph: Option<char>,
    state: DrawingContextState,
    stacks: SmallVec<DrawingContextState, 16>,
}

impl<'buf> BufferDrawingContext<'buf> {
    /// Create a new context spanning the full buffer.
    pub fn new(buffer: &'buf mut Buffer, arena: &'buf mut Graphemes) -> Self {
        let clip = buffer.bounds(); // full buffer rect
        Self {
            buffer,
            arena,
            state: DrawingContextState {
                clip,
                origin: Point::ZERO,
                border_style: None,
                color: None,
                background: None,
                text_decoration: None,
                font_weight: None,
                font_style: None,
            },
            glyph: None,
            stacks: SmallVec::new(),
        }
    }

    pub fn style(&self) -> Option<Style> {
        if self.state.text_decoration.is_none()
            && self.state.font_weight.is_none()
            && self.state.font_style.is_none()
            && self.state.color.is_none()
            && self.state.background.is_none()
        {
            return None;
        }

        let mut style = Style::new();

        let state = self.state();

        match state.text_decoration {
            Some(text_decoration) => match text_decoration {
                TextDecoration::None => {
                    style.remove(Attribute::Underline | Attribute::Strikethrough);
                }
                TextDecoration::Underline => {
                    style.insert(Attribute::Underline);
                }
                TextDecoration::Strikethrough => {
                    style.insert(Attribute::Strikethrough);
                }
            },
            None => style.remove(Attribute::Underline | Attribute::Strikethrough),
        }

        match state.font_weight {
            Some(font_weight) => match font_weight {
                FontWeight::Normal => {
                    style.remove(Attribute::Bold);
                }
                FontWeight::Bold => {
                    style.insert(Attribute::Bold);
                }
            },
            None => style.remove(Attribute::Bold),
        }

        match state.font_style {
            Some(font_style) => match font_style {
                FontStyle::Normal => {
                    style.remove(Attribute::Italic);
                }
                FontStyle::Italic => {
                    style.insert(Attribute::Italic);
                }
            },
            None => style.remove(Attribute::Italic),
        }

        match state.color {
            Some(color) => {
                style.foreground = color;
            }
            None => {
                style.foreground = Color::None;
            }
        }

        match state.background {
            Some(background) => {
                style.background = background;
            }
            None => {
                style.background = Color::None;
            }
        }

        Some(style)
    }

    pub fn styled(&mut self, style: Option<Style>) -> &mut Self {
        if let Some(style) = style {
            if style.contains(Attribute::Italic) {
                self.state.font_style.replace(FontStyle::Italic);
            }
            if style.contains(Attribute::Bold) {
                self.state.font_weight.replace(FontWeight::Bold);
            }
            if style.contains(Attribute::Underline) {
                self.state
                    .text_decoration
                    .replace(TextDecoration::Underline);
            }
            if style.contains(Attribute::Strikethrough) {
                self.state
                    .text_decoration
                    .replace(TextDecoration::Strikethrough);
            }
            if let Some(color) = style.foreground.maybe() {
                self.state.color.replace(color);
            }
            if let Some(background) = style.background.maybe() {
                self.state.background.replace(background);
            }
        }
        self
    }

    pub fn glyph(&mut self, glyph: impl Into<Option<char>>) -> &mut Self {
        self.glyph = glyph.into();
        self
    }

    pub fn get_glyph(&self) -> Option<char> {
        self.glyph
    }

    // Internal helpers
    
    fn resolve_grapheme(&self) -> Grapheme {
        self.glyph.map(Grapheme::new).unwrap_or(Grapheme::SPACE)
    }

    fn local<T: Into<U>, U: Translate<Point>>(&self, value: T) -> U::Output {
        value.into().translate(&self.state.origin)
    }
}

impl<'a> DrawingContext for BufferDrawingContext<'a> {
    type Error = DrawingContextError;

    fn state(&self) -> &DrawingContextState {
        &self.state
    }
    fn state_mut(&mut self) -> &mut DrawingContextState {
        &mut self.state
    }

    fn stacks(&self) -> &[DrawingContextState] {
        &self.stacks
    }
    fn stacks_mut(&mut self) -> &mut SmallVec<DrawingContextState, 16> {
        &mut self.stacks
    }

    fn rect(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let rect = self.local(rect);

        let grapheme = self.resolve_grapheme();
        if let Some(clipped) = self.state.clip.try_intersect(&rect) {
            let width = ' '.width().unwrap_or(0) as u16;
            for y in clipped.top()..clipped.bottom() {
                let mut x = clipped.left();

                while x.saturating_add(width) <= clipped.right() {
                    self.buffer
                        .set_grapheme((x, y), grapheme, width as usize, self.style());
                    x = x.saturating_add(width);
                }
            }
        }

        Ok(self)
    }

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl AsRef<str>,
    ) -> Result<usize, Self::Error> {
        let position = self.local(position);
        let clip = self.state.clip;

        if position.y < clip.min.y || position.y >= clip.max.y {
            return Ok(0);
        }

        let y = position.y;
        let mut x = position.x;
        let mut written = 0;
        let style = self.style();

        for grapheme in UnicodeSegmentation::graphemes(text.as_ref(), true) {
            if grapheme.contains(char::is_control) {
                continue;
            }

            let width = grapheme.width() as u16;

            if width == 0 {
                continue;
            }

            let next = x.saturating_add(width);

            if next > clip.right() {
                break;
            }

            if x >= clip.left() {
                let grapheme = self.arena.insert(grapheme);

                let index = y * self.buffer.width + x;

                written += Cells::write_grapheme(
                    &mut self.buffer[index as usize..(index + width) as usize],
                    grapheme,
                    width as usize,
                    style,
                );
            }

            x = next;
        }

        Ok(written)
    }

    fn char(&mut self, position: impl Into<Point>, char: char) -> Result<usize, Self::Error> {
        if char.is_control() {
            return Ok(0);
        }

        let width = char.width().unwrap_or(0);

        let position = self.local(position);

        if width == 0 || position.x.saturating_add(width as u16) > self.state().clip.width() {
            return Ok(0);
        }

        let grapheme = Grapheme::new(char);

        self.buffer
            .set_grapheme(position, grapheme, width, self.style())
            .ok_or(DrawingContextError::Text)
    }

    fn save(&mut self) -> &mut Self {
        self.stacks.push(self.state.clone());
        self
    }

    fn restore(&mut self) -> &mut Self {
        if let Some(previous) = self.stacks.pop() {
            self.state = previous;
        }
        self
    }

    fn resize(&mut self, size: Size) -> Result<&mut Self, Self::Error> {
        self.buffer.resize(size.width, size.height);
        self.state.clip = self.buffer.bounds();
        Ok(self)
    }

    fn finish(&mut self) -> Result<&mut Self, Self::Error> {
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
}
