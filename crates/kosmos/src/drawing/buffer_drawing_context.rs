use crate::drawing::{DrawingContext};
use crate::{Border, Buffer, Cells, DrawingContextState, FontStyle, FontWeight, Grapheme, Graphemes, Layout, TextDecoration};
use ansi::{Attribute, Color, Style};
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size, Translate};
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
            stacks: SmallVec::new(),
        }
    }

    // #[inline]
    // fn resolve(&self) -> BufferDrawingOptions {
    //     let glyph = options.glyph.unwrap_or(self.state.glyph);
    //
    //     BufferDrawingOptions {
    //         style: options.layout.map_or(self.state.style, Into::into),
    //         glyph,
    //         glyph_width: glyph.width().unwrap_or(0),
    //         border: options.border.map_or(self.state.border, Into::into),
    //     }
    // }

    fn get_style(&self) -> Option<Style> {
        if self.state.text_decoration.is_none() && self.state.font_weight.is_none() && self.state.font_style.is_none() && self.state.color.is_none() && self.state.background.is_none() {
            return None;
        }

        let mut style = Style::new();

        let state = self.state();

        match state.text_decoration {
            Some(text_decoration) => match text_decoration {
                TextDecoration::None => {
                    style.remove(Attribute::Underline | Attribute::Strikethrough);
                },
                TextDecoration::Underline => {
                    style.insert(Attribute::Underline);
                },
                TextDecoration::Strikethrough => {
                    style.insert(Attribute::Strikethrough);
                },
            },
            None => style.remove(Attribute::Underline | Attribute::Strikethrough),
        }

        match state.font_weight {
            Some(font_weight) => match font_weight {
                FontWeight::Normal => {
                    style.remove(Attribute::Bold);
                },
                FontWeight::Bold => {
                    style.insert(Attribute::Bold);
                },
            },
            None => style.remove(Attribute::Bold),
        }

        match state.font_style {
            Some(font_style) => match font_style {
                FontStyle::Normal => {
                    style.remove(Attribute::Italic);
                },
                FontStyle::Italic => {
                    style.insert(Attribute::Italic);
                },
            },
            None => style.remove(Attribute::Italic),
        }

        match state.color {
            Some(color) => {
                style.foreground = color;
            },
            None => {
                style.foreground = Color::None;
            }
        }

        match state.background {
            Some(background) => {
                style.background = background;
            },
            None => {
                style.background = Color::None;
            }
        }

        Some(style)
    }


    fn style(&mut self, style: Option<Style>) -> &mut Self {
        self
    }

    fn to_local<T: Translate<Point>>(&self, value: T) -> T::Output {
        value.translate(&self.state.origin)
    }

    fn intersect<T: Bounded, O: Bounded>(&self, rect: T) -> Option<O>
    where
        Rect: Intersect<T, Output = O>,
    {
        let result = self.state.clip.intersect(&rect);
        (!result.is_empty()).then_some(result)
    }
}

impl DrawingContext for BufferDrawingContext<'_> {
    type Error = io::Error;

    fn state(&self) -> &DrawingContextState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut DrawingContextState {
        &mut self.state
    }


    /// Intersect the current clip region with `rect`.
    ///
    /// The input is in local coordinates and will be transformed before
    /// intersection.
    fn clip(&mut self, rect: impl Into<Rect>) -> &mut Self {
        self.state.clip = self.state.clip.intersect(&self.to_local(rect.into()));
        self
    }

    /// Shift the origin by `offset`. Cumulative within a save/restore frame.
    fn translate(&mut self, offset: impl Into<Point>) -> &mut Self {
        self.state.origin += offset.into();
        self
    }

    fn rect(&mut self, rect: impl Into<Rect>) -> Result<&mut Self, Self::Error> {
        let rect = self.to_local(rect.into());

        if let Some(clipped) = self.intersect(rect) {
           let grapheme = Grapheme::new(' ');
            let width = ' '.width().unwrap_or(0) as u16;
            for y in clipped.top()..clipped.bottom() {
                let mut x = clipped.left();

                while x.saturating_add(width) <= clipped.right() {
                    self.buffer.set_grapheme(
                        Point::new(x, y),
                        grapheme,
                        width as usize,
                        self.get_style(),
                    );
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
        let position = self.to_local(position.into());
        let clip = self.state.clip;

        if position.y < clip.min.y || position.y >= clip.max.y {
            return Ok(0);
        }

        let y = position.y;
        let mut x = position.x;
        let mut written = 0;
        let style = self.get_style();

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

    fn char(
        &mut self, position: impl Into<Point>, char: char
    ) -> Result<usize, Self::Error> {
        if char.is_control() {
            return Ok(0);
        }

        let width = char.width().unwrap_or(0);

        let position = self.to_local(position.into());

        if width == 0 || position.x.saturating_add(width as u16) > self.get_clip().width() {
            return Ok(0);
        }

        self.buffer.set_grapheme(
            position,
            Grapheme::new(char),
            width as usize,
            self.get_style(),
        ).ok_or_else(|| io::Error::new(io::ErrorKind::Other, "failed to set grapheme"))
    }

    fn horizontal_line(&mut self, position: impl Into<Point>, length: u16) -> Result<&mut Self, Self::Error> {
        todo!()
    }

    fn vertical_line(&mut self, position: impl Into<Point>, length: u16) -> Result<&mut Self, Self::Error> {
        todo!()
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