use crate::{Arena, Buffer};
use crate::{
    IntoSources, PainterError, RenderCtx, RenderError, RenderSource, Source, Spacing, Surface,
};
use ansi::Style;
use geometry::{Bounded, Outer, Point, Rect, Size};
use std::ops::{Deref, DerefMut, Range};

/// A pre-baked [`RenderSource`] and [`Surface`] backed by an existing [`Buffer`].
///
/// The canvas clones its buffer into the renderer's back buffer during the
/// render pass, and reports its own size during measure. This is useful for
/// content that has already been rasterized elsewhere and needs to be fed
/// through the presenter and encoder.
pub struct Canvas<'a> {
    pub buffer: &'a mut Buffer,
    pub arena: &'a mut Arena,
}

impl RenderSource for Canvas<'_> {
    fn measure(&mut self, space: Spacing) -> Result<Size, RenderError> {
        Ok(self.buffer.size())
    }

    fn render(&mut self, ctx: &mut RenderCtx) -> Result<(), RenderError> {
        ctx.back_mut().clone_from(self.buffer);
        ctx.arena_mut().clone_from(self.arena);
        Ok(())
    }
}
impl Surface for Canvas<'_> {
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(&grapheme);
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
        let grapheme = self.arena.insert(&grapheme);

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
        self.set_text_unchecked(position, text, style);

        Ok(())
    }
}

impl Deref for Canvas<'_> {
    type Target = Buffer;

    fn deref(&self) -> &Self::Target {
        &self.buffer
    }
}
impl DerefMut for Canvas<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.buffer
    }
}
