use crate::{
    Arena, Flatten, Grapheme, Graphemes, RenderCommand, Source, Sources,
};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect, Size};
use number::Max;
use std::ops::Range;
use crate::PainterError;
use super::*;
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

impl<'a> PaintSurface for CommandSurface<'a> {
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
    ) -> Result<(), PainterError> {
        let grapheme = Grapheme::extended(grapheme, &mut *self.arena);
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands.push(RenderCommand::Move(rect.top_left()));
        self.commands
            .push(RenderCommand::Fill(rect.size(), grapheme));

        Ok(())
    }

    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = Grapheme::extended(grapheme, &mut *self.arena);
        self.commands.push(RenderCommand::Move(position));
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands.push(RenderCommand::Grapheme(grapheme));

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
    ) -> Result<(), PainterError> {
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));

        for (x, grapheme) in Flatten::new(Graphemes::extended(text, &mut *self.arena)) {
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
