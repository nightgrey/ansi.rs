use crate::{
    Arena, IntoGrapheme, IntoGraphemes, PaintSurface, RenderCommand, SegmentationExt, TryGraphemes,
};
use crate::{Context, PainterError};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect};
use number::Max;
use std::ops;
/// A [`PaintSurface`] that records drawing operations as [`RenderCommand`]s.
///
/// Text segmentation happens immediately, with one [`RenderCommand::Glyph`]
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
        rect: impl Bounded,
        char: impl IntoGrapheme,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let grapheme = self.arena.try_insert(char)?;
        self.commands
            .push(RenderCommand::Style(style.into().unwrap_or_default()));
        self.commands.push(RenderCommand::Move(rect.top_left()));
        self.commands
            .push(RenderCommand::Fill(rect.size(), grapheme));
        Ok(())
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl IntoGrapheme,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        match self.arena.try_insert(char) {
            Ok(grapheme) => {
                self.commands.push(RenderCommand::Move(position.into()));
                self.commands
                    .push(RenderCommand::Style(style.into().unwrap_or_default()));
                self.commands.push(RenderCommand::Glyph(grapheme));
                Ok(())
            }
            Err(_) => Err(PainterError::Other),
        }
    }

    /// Segments `text` *now* and records one [`RenderCommand::Glyph`] per cluster.
    ///
    /// The display list feeds the encoder, never the wire directly, so nothing
    /// by not keeping runs whole — and keeping them whole is impossible anyway
    /// while the list outlives the call (see [`RenderCommand`]).
    ///
    /// Zero-width clusters and control characters are dropped; a cluster wider
    /// than the remaining clip is not split, it is simply where drawing stops.
    fn text(
        &mut self,
        range: ops::Range<impl Into<Point>>,
        text: &str,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let style = style.into();

        let start = range.start.into();
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        for (x, grapheme) in text
            .segment()
            .graphemes()
            .with(&mut self.arena)
            .unwrap_or_replacement()
            .enumerate()
        {
            self.commands
                .push(RenderCommand::Move(Point::new(x as u16, start.y)));
            self.commands.push(RenderCommand::Glyph(grapheme));
        }
        Ok(())
    }
}
