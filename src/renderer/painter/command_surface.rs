use crate::{Arena, Columns, PaintSurface, RenderCommand, GraphemeSource, GraphemeSources};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect};
use number::Max;
use crate::PainterError;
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
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let style = style.into();

        let grapheme = self.arena.insert(char);
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands.push(RenderCommand::Move(rect.top_left()));
        self.commands
            .push(RenderCommand::Fill(rect.size(), grapheme));

        Ok(())
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let style = style.into();

        let grapheme = self.arena.insert(char);
        self.commands.push(RenderCommand::Move(position.into()));
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
        self.commands.push(RenderCommand::Glyph(grapheme));

        Ok(())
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
        position: impl Into<Point>,
        text: impl GraphemeSources,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let style = style.into();

        let position = position.into();
        self.commands
            .push(RenderCommand::Style(style.unwrap_or_default()));
         for (x, grapheme) in Columns::new(text.with_arena(&mut *self.arena)).enumerate() {
            self.commands
                .push(RenderCommand::Move(Point::new(x as u16, position.y)));
            self.commands.push(RenderCommand::Glyph(grapheme));
        }
        Ok(())
    }
}
