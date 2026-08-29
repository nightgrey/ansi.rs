use crate::{
    Arena, Buffer, Cell, Cells, Grapheme, Graphemes, IntoSources, PainterError, RenderCommand,
    Source,
};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect};
use std::ops::Range;

pub trait Surface {
    fn bounds(&self) -> Option<Rect> {
        None
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
    fn text(
        &mut self,
        position: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
}

pub trait SurfaceMut: Surface {}

#[derive(Debug)]
pub struct BufferSurface<'a> {
    pub buffer: &'a mut Buffer,
    pub arena: &'a mut Arena,
}

impl<'a> BufferSurface<'a> {
    pub fn new(buffer: &'a mut Buffer, arena: &'a mut Arena) -> Self {
        Self { buffer, arena }
    }
}

impl Surface for BufferSurface<'_> {
    fn bounds(&self) -> Option<Rect> {
        Some(self.buffer.rect())
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(grapheme);

        let left = rect.left();
        let right = rect.right();
        for y in rect.range_y() {
            let start = y * self.buffer.width + left;
            let row = &mut self.buffer[start..start + (right - left)];

            match style {
                Some(style) => row.fill(Cell {
                    grapheme: Grapheme::SPACE,
                    style,
                }),
                None => {
                    for cell in row {
                        cell.grapheme = Grapheme::SPACE;
                    }
                }
            }
        }

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(grapheme);

        self.buffer
            .set_grapheme_unchecked(position, grapheme, style); // + width bookkeeping

        Ok(())
    }

    fn text(
        &mut self,
        position: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.buffer.set_text_unchecked(position, text, style);

        Ok(())
    }
}
impl SurfaceMut for BufferSurface<'_> {}

#[derive(Debug)]
pub struct CommandSurface<'a> {
    pub commands: &'a mut Vec<RenderCommand>,
    pub arena: &'a mut Arena,
}

impl<'a> CommandSurface<'a> {
    pub fn new(commands: &'a mut Vec<RenderCommand>, arena: &'a mut Arena) -> Self {
        Self { commands, arena }
    }
}

impl Surface for CommandSurface<'_> {
    /// One [`RenderCommand::Fill`], not a command per cell — the rasterizer
    /// expands it, and a rectangle is what the caller meant.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands.push(RenderCommand::Move(rect.top_left()));
        self.commands
            .push(RenderCommand::Fill(rect.size(), Grapheme::inline(grapheme)));

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.commands.push(RenderCommand::Move(position));
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands
            .push(RenderCommand::Grapheme(Grapheme::inline(grapheme)));

        Ok(())
    }

    /// Segments `text` *now* and records one [`RenderCommand::Grapheme`] per cluster.
    ///
    /// The display list feeds the rasterizer, never the wire, so nothing is lost
    /// by not keeping runs whole — and keeping them whole is impossible anyway
    /// while the list outlives the call (see [`DrawingContext::text`]).
    ///
    /// Zero-width clusters and control characters are dropped; a cluster wider
    /// than the remaining clip is not split, it is simply where drawing stops.
    fn text(
        &mut self,
        range: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));

        for (x, grapheme) in Cells::new(Graphemes::extended(text, &mut *self.arena)) {
            let width = u16::from(grapheme.column_width());
            if range.start.x.saturating_add(width) > range.end.x {
                break;
            }

            self.commands
                .push(RenderCommand::Move(Point::new(x as u16, range.start.y)));
            self.commands.push(RenderCommand::Grapheme(grapheme));
        }

        Ok(())
    }
}
impl Surface for Vec<RenderCommand> {
    /// One [`RenderCommand::Fill`], not a command per cell — the rasterizer
    /// expands it, and a rectangle is what the caller meant.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.push(RenderCommand::Style(style.unwrap_or_default()));
        self.push(RenderCommand::Move(rect.top_left()));
        self.push(RenderCommand::Fill(rect.size(), Grapheme::inline(grapheme)));

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.push(RenderCommand::Move(position));
        self.push(RenderCommand::Style(style.unwrap_or_default()));
        self.push(RenderCommand::Grapheme(Grapheme::inline(grapheme)));

        Ok(())
    }

    /// Segments `text` *now* and records one [`RenderCommand::Grapheme`] per cluster.
    ///
    /// The display list feeds the rasterizer, never the wire, so nothing is lost
    /// by not keeping runs whole — and keeping them whole is impossible anyway
    /// while the list outlives the call (see [`DrawingContext::text`]).
    ///
    /// Zero-width clusters and control characters are dropped; a cluster wider
    /// than the remaining clip is not split, it is simply where drawing stops.
    fn text(
        &mut self,
        range: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.push(RenderCommand::Style(style.unwrap_or_default()));

        for (x, grapheme) in Cells::new(Graphemes::inline(text)) {
            let width = u16::from(grapheme.column_width());
            if range.start.x.saturating_add(width) > range.end.x {
                break;
            }

            self.push(RenderCommand::Move(Point::new(x as u16, range.start.y)));
            self.push(RenderCommand::Grapheme(grapheme));
        }

        Ok(())
    }
}

impl Surface for Buffer {
    fn bounds(&self) -> Option<Rect> {
        Some(self.rect())
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = grapheme.try_inline().map_err(|e| PainterError::Char)?;
        for y in rect.top()..rect.bottom() {
            for x in rect.left()..rect.right() {
                self.set_grapheme((x, y), grapheme, style);
            }
        }

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = grapheme.try_inline().map_err(|e| PainterError::Char)?;

        self.set_grapheme_unchecked(position, grapheme, style); // + width bookkeeping

        Ok(())
    }

    fn text(
        &mut self,
        position: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.set_text_unchecked(position, text, style);

        Ok(())
    }
}
