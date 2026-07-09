use crate::drawing::{DrawingContext, DrawingOptions};
use crate::{Border, Buffer, Graphemes, Layout};
use ansi::Style;
use geometry::{Bounded, Intersect, Outer, Point, Rect, Size, Translate};
use smallvec::SmallVec;
use std::io;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Snapshot of all context state, pushed/popped via save/restore.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    clip: Rect,
    origin: Point,
    style: Style,
    border: Border,
    glyph: char,
}

#[derive(Debug, Clone, Copy)]
struct BufferDrawingOptions {
    style: Style,
    glyph: char,
    glyph_width: usize,
    border: Border,
}

/// 2D drawing context for terminal buffers.
///
/// Modeled after HTML Canvas — mutable "current state" with a save/restore
/// stack. All coordinates are relative to `origin`; all draws are clipped
/// to the current clip rect.
#[derive(Debug)]
pub struct BufferDrawingContext<'a> {
    buffer: &'a mut Buffer,
    arena: &'a mut Graphemes,
    state: State,
    stacks: SmallVec<State, 16>,
}

impl<'buf> BufferDrawingContext<'buf> {
    /// Create a new context spanning the full buffer.
    pub fn new(buffer: &'buf mut Buffer, arena: &'buf mut Graphemes) -> Self {
        let clip = buffer.bounds(); // full buffer rect
        Self {
            buffer,
            arena,
            state: State {
                clip,
                origin: Point::ZERO,
                style: Style::None,
                glyph: ' ',
                border: Border::None,
            },
            stacks: SmallVec::new(),
        }
    }

    #[inline]
    fn resolve(&self, options: DrawingOptions) -> BufferDrawingOptions {
        let glyph = options.glyph.unwrap_or(self.state.glyph);

        BufferDrawingOptions {
            style: options.layout.map_or(self.state.style, Into::into),
            glyph,
            glyph_width: glyph.width().unwrap_or(0),
            border: options.border.map_or(self.state.border, Into::into),
        }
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

impl<'a> DrawingContext for BufferDrawingContext<'a> {
    type Error = io::Error;

    fn current_clip(&self) -> Rect {
        self.state.clip
    }

    fn current_style(&self) -> Layout {
        self.state.style.into()
    }

    fn current_glyph(&self) -> char {
        self.state.glyph
    }

    fn current_border_style(&self) -> Border {
        self.state.border
    }

    fn style(&mut self, style: Layout) -> &mut Self {
        self.state.style = style.into();
        self
    }

    fn glyph(&mut self, glyph: char) -> &mut Self {
        self.state.glyph = glyph;
        self
    }

    fn border_style(&mut self, border: Border) -> &mut Self {
        self.state.border = border;
        self
    }

    /// Intersect the current clip region with `rect`.
    ///
    /// The input is in local coordinates and will be transformed before
    /// intersection.
    fn clip(&mut self, rect: Rect) -> &mut Self {
        self.state.clip = self.state.clip.intersect(&self.to_local(rect));
        self
    }

    /// Shift the origin by `offset`. Cumulative within a save/restore frame.
    fn translate(&mut self, offset: Point) -> &mut Self {
        self.state.origin += offset;
        self
    }

    fn rect_with(&mut self, rect: Rect, options: DrawingOptions) -> Result<&mut Self, Self::Error> {
        let rect = self.to_local(rect);
        let options = self.resolve(options);

        if options.glyph_width == 0 {
            return Ok(self);
        }

        if let Some(clipped) = self.intersect(rect) {
            let mut encoded = [0; 4];
            let grapheme = options.glyph.encode_utf8(&mut encoded);
            let width = options.glyph_width as u16;

            for y in clipped.top()..clipped.bottom() {
                let mut x = clipped.left();

                while x.saturating_add(width) <= clipped.right() {
                    self.buffer.set_grapheme(
                        Point::new(x, y),
                        grapheme,
                        options.glyph_width,
                        Some(options.style),
                        self.arena,
                    );
                    x = x.saturating_add(width);
                }
            }
        }

        Ok(self)
    }

    fn text_with(
        &mut self,
        position: Point,
        text: &str,
        options: DrawingOptions,
    ) -> Result<usize, Self::Error> {
        let position = self.to_local(position);
        let options = self.resolve(options);
        let clip = self.state.clip;

        if position.y < clip.min.y || position.y >= clip.max.y {
            return Ok(0);
        }

        let mut col = position.x;
        let mut written = 0;

        for grapheme in UnicodeSegmentation::graphemes(text, true) {
            if grapheme.contains(char::is_control) {
                continue;
            }

            let width = grapheme.width() as u16;

            if width == 0 {
                continue;
            }

            let next = col.saturating_add(width);

            if next > clip.right() {
                break;
            }

            if col >= clip.left() {
                self.buffer.set_grapheme(
                    Point::new(col, position.y),
                    grapheme,
                    width as usize,
                    Some(options.style),
                    self.arena,
                );
                written += width as usize;
            }

            col = next;
        }

        Ok(written)
    }

    fn char_with(
        &mut self,
        position: Point,
        ch: char,
        options: DrawingOptions,
    ) -> Result<usize, Self::Error> {
        if ch.is_control() {
            return Ok(0);
        }

        let position = self.to_local(position);
        let options = self.resolve(options);
        let width = ch.width().unwrap_or(0);

        if width == 0 {
            return Ok(0);
        }

        let bounds = Rect::new(position.x, position.y, width as u16, 1);

        if self.state.clip.intersect(&bounds) != bounds {
            return Ok(0);
        }

        let mut encoded = [0; 4];
        self.buffer.set_grapheme(
            position,
            ch.encode_utf8(&mut encoded),
            width,
            Some(options.style),
            self.arena,
        );

        Ok(width)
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
