use crate::{Arena, BorderStyle, Brush, Buffer, Context, Graphemes, IntoGrapheme, IntoGraphemes, PaintContext, PaintError, PaintSurface, Painter, SegmentationExt, StyleBrush};
use derive_more::{AsMut, AsRef, Deref, DerefMut, IntoIterator};
use unicode_segmentation::UnicodeSegmentation;
use geometry::{Bounded, Point, Rect};

pub type SurfaceRef<'a> = Surface<&'a mut Buffer, &'a mut Arena>;

#[derive(Deref, DerefMut, IntoIterator, AsRef, AsMut, Clone, PartialEq, Copy)]
pub struct Surface<B = Buffer, A = Arena> {
    #[deref]
    #[deref_mut]
    #[into_iterator(owned, ref, ref_mut)]
    #[as_ref]
    #[as_mut]
    pub buffer: B,
    pub arena: A,
}

impl<B, A> Surface<B, A> {
    pub fn new(buffer: B, arena: A) -> Self {
        Self { buffer, arena }
    }
}
impl Surface {
    pub fn as_ref(&mut self) -> SurfaceRef<'_> {
        SurfaceRef {
            buffer: &mut self.buffer,
            arena: &mut self.arena,
        }
    }
}

impl<'a> PaintSurface for SurfaceRef<'a> {
    fn rect(&self) -> Rect {
        self.buffer.rect()
    }
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl StyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.buffer
            .write(position.into(), text.segment().graphemes_with(&mut self.arena).unwrap_or_replacement(), style)
            .map(|_| self)
            .ok_or(PaintError::Other)
    }

    fn fill(&mut self, rect: impl Bounded, brush: impl Brush) -> Result<&mut Self, PaintError> {
        self.buffer
            .fill(rect, brush)
            .map(|_| self)
            .ok_or(PaintError::Other)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl IntoGrapheme,
        style: impl StyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.buffer
            .put(position.into(), self.arena.try_insert(char)?, style)
            .map(|_| self)
            .ok_or(PaintError::Other)
    }
}

impl PaintSurface for Surface {
    fn rect(&self) -> Rect {
        self.buffer.rect()
    }
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl StyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.as_ref().text(position, text, style)?;
        Ok(self)
    }

    fn fill(&mut self, rect: impl Bounded, brush: impl Brush) -> Result<&mut Self, PaintError> {
        self.as_ref().fill(rect, brush)?;
        Ok(self)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        grapheme: impl IntoGrapheme,
        style: impl StyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.as_ref().put(position, grapheme, style)?;
        Ok(self)
    }

    fn border(
        &mut self,
        rect: impl Bounded,
        border: BorderStyle,
        style: impl StyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.as_ref().border(rect, border, style)?;
        Ok(self)
    }

    /// Draw a horizontal line from `position` to the right, `width` cells long.
    ///
    /// A [`fill`](Self::fill) of a `width × 1` rectangle.
    fn horizontal_line(
        &mut self,
        position: impl Into<Point>,
        width: u16,
        grapheme: impl IntoGrapheme,
        style: impl StyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.as_ref()
            .horizontal_line(position, width, grapheme, style)?;
        Ok(self)
    }

    /// Draw a vertical line from `position` downwards, `height` cells long.
    ///
    /// A [`fill`](Self::fill) of a `1 × height` rectangle.
    fn vertical_line(
        &mut self,
        position: impl Into<Point>,
        height: u16,
        grapheme: impl IntoGrapheme,
        style: impl StyleBrush,
    ) -> Result<&mut Self, PaintError> {
        self.as_ref()
            .vertical_line(position, height, grapheme, style)?;
        Ok(self)
    }
}
impl Painter<Surface> {
    pub fn buffer(&self) -> &Buffer {
        &self.surface().buffer
    }

    pub fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.surface_mut().buffer
    }

    pub fn arena(&self) -> &Arena {
        &self.surface().arena
    }

    pub fn arena_mut(&mut self) -> &mut Arena {
        &mut self.surface_mut().arena
    }
}
impl Painter<SurfaceRef<'_>> {
    pub fn buffer(&self) -> &Buffer {
        &self.surface().buffer
    }

    pub fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.surface_mut().buffer
    }

    pub fn arena(&self) -> &Arena {
        &self.surface().arena
    }

    pub fn arena_mut(&mut self) -> &mut Arena {
        &mut self.surface_mut().arena
    }
}
