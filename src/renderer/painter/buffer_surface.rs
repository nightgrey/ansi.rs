use crate::{Arena, Buffer, Cell, PainterError, Source, Sources, Surface};
use ansi::Style;
use geometry::{Bounded, Outer, Size};
use geometry::{Point, Rect};
use std::ops::Range;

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

impl<'a> Surface for BufferSurface<'a> {
    fn bounds(&self) -> Rect {
        self.buffer.rect()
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
    ) -> Result<(), PainterError> {
        let grapheme = self.arena.insert(grapheme);

        self.buffer.put_unchecked(position, grapheme, style);

        Ok(())
    }

    fn text(
        &mut self,
        position: Range<Point>,
        text: impl Sources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.buffer.text_unchecked(position, text, style);

        Ok(())
    }
}
