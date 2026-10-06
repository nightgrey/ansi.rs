use crate::{
    Arena, Buffer, Cell, Cells, Grapheme, Graphemes, PaintError, PaintSurface,
    RenderCommand, Source, Sources,
};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect};
use number::Max;
use std::ops::Range;

/// The floor of the paint pipeline: a [`Buffer`] plus the [`Arena`] its
/// graphemes are interned into.
///
/// This is the only [`PaintSurface`] that touches cells, so clipping and
/// damage tracking have exactly one implementation. Both the retained
/// ([`Document`](crate::Document)) and immediate (`Painter`) paths paint
/// through it.
#[derive(Debug)]
pub struct Surface<'a> {
    pub buffer: &'a mut Buffer,
    pub arena: &'a mut Arena,
}
impl<'a> Surface<'a> {
    pub fn new(buffer: &'a mut Buffer, arena: &'a mut Arena) -> Self {
        Self { buffer, arena }
    }
}
impl PaintSurface for Surface<'_> {
    fn bounds(&self) -> Rect {
        self.buffer.rect()
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PaintError> {
        let grapheme = self.arena.insert(grapheme);

        let left = rect.left();
        let right = rect.right();
        for y in rect.range_y() {
            let start = y * self.buffer.width() + left;
            let row = &mut self.buffer[start..start + (right - left)];

            match style {
                Some(style) => row.fill(Cell { grapheme, style }),
                None => {
                    for cell in row {
                        cell.grapheme = grapheme;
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
    ) -> Result<(), PaintError> {
        let grapheme = self.arena.insert(grapheme);

        self.buffer.set_text_unchecked(position, grapheme, style);

        Ok(())
    }

    fn text(
        &mut self,
        position: Range<Point>,
        text: impl Sources,
        style: Option<Style>,
    ) -> Result<(), PaintError> {
        self.buffer.set_text_unchecked(position, text, style);

        Ok(())
    }
}

/// A [`PaintSurface`] that records drawing operations as [`RenderCommand`]s.
///
/// Text segmentation happens immediately, with one [`RenderCommand::Grapheme`]
/// per cluster. The display list feeds the encoder, never the wire, so
/// nothing is lost by not keeping runs whole. An [`Arena`] is required for
/// grapheme interning.
#[derive(Debug)]
pub struct CommandSurface<'a> {
    pub commands: &'a mut Vec<RenderCommand>,
    pub arena: &'a mut Arena,
}

impl PaintSurface for CommandSurface<'_> {
    fn bounds(&self) -> Rect {
        Rect::MAX
    }
    /// One [`RenderCommand::Fill`], not a command per cell — the encoder
    /// expands it, and a rectangle is what the caller meant.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PaintError> {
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
    ) -> Result<(), PaintError> {
        self.commands.push(RenderCommand::Move(position));
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands
            .push(RenderCommand::Grapheme(Grapheme::inline(grapheme)));

        Ok(())
    }

    /// Segments `text` *now* and records one [`RenderCommand::Grapheme`] per cluster.
    ///
    /// The display list feeds the encoder, never the wire directly, so nothing
    /// by not keeping runs whole — and keeping them whole is impossible anyway
    /// while the list outlives the call (see [`RenderCommand`]).
    ///
    /// Zero-width clusters and control characters are dropped; a cluster wider
    /// than the remaining clip is not split, it is simply where drawing stops.
    fn text(
        &mut self,
        range: Range<Point>,
        text: impl Sources,
        style: Option<Style>,
    ) -> Result<(), PaintError> {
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
