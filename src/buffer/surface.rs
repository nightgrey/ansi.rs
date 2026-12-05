use crate::{
    Arena, BorderStyle, Buffer, Context, IntoBrush,
    IntoGrapheme, IntoStyleBrush, PaintContext, PaintError, PaintSurface, Painter,
};
use derive_more::{AsMut, AsRef, Deref, DerefMut, IntoIterator};
use geometry::{Bounded, Point, Rect};

#[derive(Deref, DerefMut, IntoIterator, AsRef, AsMut, Clone, PartialEq, Copy)]
pub struct Surface<B = Buffer, A = Arena> {
    #[deref]
    #[deref_mut]
    #[into_iterator(owned, ref, ref_mut)]
    #[as_ref(forward)]
    #[as_mut(forward)]
    pub buffer: B,
    pub arena: A,
}

impl<B, A> Surface<B, A> {
    pub fn new(buffer: B, arena: A) -> Self {
        Self { buffer, arena }
    }
}

pub type SurfaceRef<'a> = Surface<&'a mut Buffer, &'a mut Arena>;

impl PaintSurface for Surface {
    fn rect(&self) -> Rect {
        self.buffer.rect()
    }
    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        SurfaceRef::new(&mut self.buffer, &mut self.arena).text(position, text, style)?;
        Ok(self)
    }

    fn fill(&mut self, rect: impl Bounded, brush: impl IntoBrush) -> Result<&mut Self, PaintError> {
        SurfaceRef::new(&mut self.buffer, &mut self.arena).fill(rect, brush)?;
        Ok(self)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        grapheme: impl IntoGrapheme,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        SurfaceRef::new(&mut self.buffer, &mut self.arena).put(position, grapheme, style)?;
        Ok(self)
    }

    fn border(
        &mut self,
        rect: impl Bounded,
        border: BorderStyle,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        SurfaceRef::new(&mut self.buffer, &mut self.arena).border(rect, border, style)?;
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
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        SurfaceRef::new(&mut self.buffer, &mut self.arena)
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
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        SurfaceRef::new(&mut self.buffer, &mut self.arena)
            .vertical_line(position, height, grapheme, style)?;
        Ok(self)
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
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        let position = position.into();

        unsafe {
            self.buffer
                .text_unchecked(
                    position..Point::new(self.buffer.width(), position.y),
                    text,
                    style.into_with(&mut self.arena)?,
                )
                .ok_or(PaintError::Other)?;
        }
        Ok(self)
    }

    fn fill(&mut self, rect: impl Bounded, brush: impl IntoBrush) -> Result<&mut Self, PaintError> {
        self.buffer.fill(rect, brush.into_with(&mut self.arena)?);
        Ok(self)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl IntoGrapheme,
        style: impl IntoStyleBrush,
    ) -> Result<&mut Self, PaintError> {
        unsafe {
            self.buffer.put_unchecked(
                position.into(),
                self.arena.try_insert(char)?,
                style.into_with(&mut self.arena)?,
            )
        }
        .ok_or(PaintError::Other)?;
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
