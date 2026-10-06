use crate::{Arena, Cell, DoubleBuffer, Glyphs, Grapheme, PaintError, Surface};
use crate::{Diff, Encoder, Presenter, ScreenContext, Scroll};
use ansi::Style;
use geometry::{Bounded, Point, Size};
use std::fmt::Debug;
use std::io::{self, Write};
use thiserror::Error;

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

    pub fn ctx(&mut self) -> Surface<'_> {
        Surface::new(&mut self.buffer.back, &mut self.arena)
    }

    /// Reconciles the buffers and the encoder with a solved viewport.
    ///
    /// A mode switch or an extent change invalidates the screen belief and
    /// resizes the buffers. Call this after the geometry is solved and before
    /// painting, so the surface the content paints into is already the right
    /// size.
    pub fn sync(&mut self, ctx: &ScreenContext) -> Result<(), RenderError>
    where
        W: Write,
    {
        if ctx.diff(Diff::Mode | Diff::Size) {
            self.buffer.resize(ctx.size());
            self.encoder.invalidate()?;
        }

        Ok(())
    }

    pub fn render(&mut self) -> Result<(), RenderError>
    where
        W: Write,
    {
        let Self {
            buffer,
            presenter,
            encoder,
            arena,
        } = self;

        let glyphs = Glyphs {
            arena: &*arena,
            size: buffer.back.size(),
        };
        encoder.encode(presenter.present(&mut buffer.front, &buffer.back), &glyphs)?;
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
    Paint(#[from] PaintError),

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
