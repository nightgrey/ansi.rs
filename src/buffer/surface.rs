use crate::{
    Arena, Buffer, Cell, Context, GraphemesIterator, IntoSources, PaintSurface, Painter,
    PainterError, SegmentationExt, Source,
};
use ansi::Style;
use derive_more::{AsMut, AsRef, Deref, DerefMut, IntoIterator};
use geometry::{Bounded, Outer, Point, Rect};
use maybe::Maybe;

#[derive(Deref, DerefMut, IntoIterator, AsRef, AsMut, Clone, PartialEq, Copy)]
pub struct BaseSurface<B = Buffer, A = Arena> {
    #[deref]
    #[deref_mut]
    #[into_iterator(owned, ref, ref_mut)]
    #[as_ref(forward)]
    #[as_mut(forward)]
    pub buffer: B,
    pub arena: A,
}

pub type Surface = BaseSurface<Buffer, Arena>;
pub type SurfaceRef<'a> = BaseSurface<&'a mut Buffer, &'a mut Arena>;

impl<B, A> BaseSurface<B, A> {
    pub fn new(buffer: B, arena: A) -> Self {
        Self { buffer, arena }
    }
}

impl PaintSurface for Surface {
    fn bounds(&self) -> Rect {
        self.buffer.rect()
    }
    fn fill(
        &mut self,
        rect: impl Bounded,
        char: impl Source,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let style = style.into();

        let grapheme = self.arena.try_insert(char)?;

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
        position: impl Into<Point>,
        char: impl Source,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        unsafe {
            self.buffer
                .put_unchecked(position.into(), self.arena.try_insert(char), style)
        }
        .map(|_| ())
        .ok_or(PainterError::Other)
    }

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let point = position.into();
        unsafe {
            self.buffer.write_unchecked(
                point..Point::new(self.buffer.width(), point.y),
                text.segment().graphemes().with(&mut self.arena),
                style,
            )
        }
        .map(|_| ())
        .ok_or(PainterError::Other)
    }
}
impl<'a> PaintSurface for SurfaceRef<'a> {
    fn bounds(&self) -> Rect {
        self.buffer.rect()
    }
    fn fill(
        &mut self,
        rect: impl Bounded,
        char: impl Source,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let style = style.into();
        let grapheme = self.arena.try_insert(char)?;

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
        position: impl Into<Point>,
        char: impl Source,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        unsafe {
            self.buffer
                .put_unchecked(position.into(), self.arena.try_insert(char)?, style)
        }
        .ok_or(PainterError::Other)?;
        Ok(())
    }

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: &str,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        let position = position.into();
        // A single point names the *start* of a run, not one cell: write across
        // the rest of the row so `text` paints a whole line.
        let width = usize::from(self.buffer.width());
        let start = usize::from(position.y) * width + usize::from(position.x);
        let row_end = (usize::from(position.y) + 1) * width;
        unsafe { self.buffer.text_unchecked(start..row_end, text, style) }
            .ok_or(PainterError::Other)?;
        Ok(())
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
