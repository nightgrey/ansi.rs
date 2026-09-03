use crate::{Arena, BufferSurface, Cell, IntoSources, Painter, PainterError, Screen, Source, Surface};
use crate::{Buffer, Grapheme, Spacing, DoubleBuffer};
use crate::{Diff, Encoder, ScreenContext, Presenter, Scroll};
use ansi::Style;
use geometry::{Bounded, Bounds, Outer, Point, Rect, Size};
use std::fmt::Debug;
use std::io::{self, Cursor, Write};
use std::ops::Range;
use thiserror::Error;
use utils::Delta;

/// Owns one frame's worth of machinery: the content, the double buffer it is
/// rasterized into, the diff, and the writer.
///
/// Generic over [`RenderSource`] rather than over a separate "renders commands" trait —
/// those collapsed once `paint` started returning a display list instead of
/// writing cells.
pub struct Renderer<W> {
    pub arena: Arena,
    pub buffer: DoubleBuffer,
    pub presenter: Presenter,
    pub encoder: Encoder<W>,
}

impl<W> Renderer<W> {
    pub fn new(out: W, size: Size) -> Self {
        Self {
            arena: Arena::new(),
            buffer: DoubleBuffer::new(size.width, size.height),
            presenter: Presenter::new(),
            encoder: Encoder::new(out),
        }
    }

    pub fn ctx(&mut self) -> Painter<RenderContext>{
        Painter::new(RenderContext {
            buffer: &mut self.buffer,
            arena: &mut self.arena
        })
    }
    
    pub fn render(&mut self, screen: &mut ScreenContext) -> Result<(), RenderError> where W: Write {
        let Self {
            buffer,
            presenter,
            encoder,
            arena
        } = self;

        if screen.diff(Diff::Mode | Diff::Size) {
            buffer.resize(screen.size());
            encoder.invalidate()?;
        }

        encoder.encode(
            presenter.present(&mut buffer.front, &buffer.back),
            &mut RenderContext {
                buffer,
                arena,
            },
        )?;
        encoder.flush()?;
        // Only after the bytes are out: `front` now models the screen.
        buffer.swap();

        Ok(())
    }
    
    pub fn resize(&mut self, size: Size) {
        self.buffer.resize(size);
        self.buffer.invalidate();
    }

    pub fn invalidate(&mut self) {
        self.buffer.invalidate()
    }
}

impl<W: Write + Debug> Debug for Renderer<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("buffer", &self.buffer)
            .field("presenter", &self.presenter)
            .field("encoder", &self.encoder)
            .finish()
    }
}

#[derive(Debug)]
pub struct RenderContext<'a> {
    pub buffer: &'a mut DoubleBuffer,
    pub arena: &'a mut Arena,
}
impl<'a> RenderContext<'a> {
    pub fn new(buffer: &'a mut DoubleBuffer, arena: &'a mut Arena) -> Self {
        Self {
            buffer,
            arena,
        }
    }
    pub fn front(&self) -> &Buffer {
        &self.buffer.front
    }

    pub fn back(&mut self) -> &mut Buffer {
        &mut self.buffer.back
    }

    pub fn arena(&mut self) -> &mut Arena {
        self.arena
    }

    pub fn size(&self) -> Size {
        self.buffer.back.size()
    }
}
impl Surface for RenderContext<'_> {
    fn bounds(&self) -> Option<Rect> {
        Some(self.buffer.back.rect())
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
            let start = y * self.buffer.back.width() + left;
            let row = &mut self.buffer.back[start..start + (right - left)];

            match style {
                Some(style) => row.fill(Cell {
                    grapheme,
                    style,
                }),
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

        self.buffer.back
            .set_text_unchecked(position, grapheme, style); // + width bookkeeping

        Ok(())
    }

    fn text(
        &mut self,
        position: Range<Point>,
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        self.buffer.back.set_text_unchecked(position, text, style);

        Ok(())
    }
}
impl Bounded<u16> for RenderContext<'_> {
    /// Returns the minimum horizontal point of the bounding rectangle.
    fn min_x(&self) -> u16 {
        self.buffer.back.min_x()
    }
    /// Returns the minimum vertical point of the bounding rectangle.
    fn min_y(&self) -> u16 {
        self.buffer.back.min_y()
    }

    /// Returns the maximum horizontal point of the bounding rectangle.
    fn max_x(&self) -> u16 {
        self.buffer.back.max_x()
    }
    /// Returns the maximum vertical point of the bounding rectangle.
    fn max_y(&self) -> u16 {
        self.buffer.back.max_y()
    }

}
/// Anything that can go wrong producing a frame.
///
/// This absorbed the former `DrawError`, whose four variants were a strict
/// subset — two error types that could only ever wrap each other.
#[derive(Debug, Error)]
pub enum RenderError {
    #[error("measure failed")]
    Measure,
    #[error("layout failed")]
    Layout,
    #[error("drawing context error")]
    Paint(#[from] PainterError),

    #[error("encoder error")]
    Encode,
    #[error("I/O error")]
    Io(#[from] io::Error),
    #[error("other error")]
    Other,
}
impl From<RenderError> for io::Error {
    fn from(value: RenderError) -> Self {
        match value {
            RenderError::Io(io) => io,
            _ => io::ErrorKind::Other.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderCommand {
    /// Move the cursor to the given cell position (0-indexed).
    Move(Point),
    /// Change the active style for subsequent output.
    Style(Style),
    /// Print one grapheme at the cursor position.
    Grapheme(Grapheme),
    /// Print one cell (grapheme + style) at the cursor position.
    Cell(Cell),
    /// Fill a rectangle with the given grapheme, row by row.
    Fill(Size, Grapheme),
    /// Scroll a region up (positive `by`) or down (negative `by`).
    Scroll(Scroll),
    /// Address the viewport origin and erase everything below it. Emitted
    /// at the head of a frame that invalidated the screen model (resize,
    /// mode switch) — the terminal may still show rows from a larger
    /// viewport that the cell diff knows nothing about.
    ClearToEnd,
}
