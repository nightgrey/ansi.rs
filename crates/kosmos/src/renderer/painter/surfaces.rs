use std::ops::Range;
use crate::{Arena, Buffer, Surface, PainterError, RenderCommand, DrawingContextError, DrawingContextExt, Grapheme, IntoSource, DrawingContext, IntoSources, Graphemes, TryGraphemes, Cells};
use ansi::{Style};
use geometry::{Bounded, Outer, Point, Rect};

#[derive(Debug)]
pub struct BufferSurface<'a> {
    pub buffer: &'a mut Buffer,
    pub arena: &'a mut Arena,
}

impl Surface for BufferSurface<'_> {
    fn fill(&mut self, rect: Rect, grapheme: char, style:  Option<Style>) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(grapheme);
        for y in rect.top()..rect.bottom() {
            for x in rect.left()..rect.right() {
                self.buffer.set_grapheme((x, y), grapheme, style);
            }
        }

        Ok(())
    }

    fn put(&mut self, position: Point, grapheme: char, style: Option<Style>) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(grapheme);

        self.buffer
            .set_grapheme_unchecked(position, grapheme, style); // + width bookkeeping

        Ok(())
    }

    fn text(&mut self, position: Range<Point>, text: &str, style: Option<Style>) -> Result<(), PainterError> {
        self.buffer.set_string_unchecked(
            position,
            text,
            style,
        );

        Ok(())
    }
}

pub struct CommandSurface<'a> {
    commands: &'a mut Vec<RenderCommand>,
    arena: &'a mut Arena,
}
impl Surface for CommandSurface<'_> {

    /// One [`RenderCommand::Fill`], not a command per cell — the rasterizer
    /// expands it, and a rectangle is what the caller meant.
    fn fill(&mut self, rect: Rect, grapheme: char, style: Option<Style>) -> Result<(), PainterError> {
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
            self.commands.push(RenderCommand::Move(rect.top_left()));
            self.commands
                .push(RenderCommand::Fill(rect.size(), Grapheme::inline(grapheme)));

        Ok(())
    }

    fn put(
        &mut self,
        position: Point, grapheme: char, style: Option<Style>
    ) -> Result<(), PainterError> {
        self.commands.push(RenderCommand::Move(position));
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands.push(RenderCommand::Grapheme(Grapheme::inline(grapheme)));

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
        &mut self, range: Range<Point>, text: &str, style: Option<Style>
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
