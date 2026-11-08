use crate::{
    Arena, BufferSurface, Cell, Target, DoubleBuffer, Grapheme, Painter, PainterError, Surface,
    Viewport, ViewportMode,
};
use crate::{Encoder, Presenter, Scroll};
use ansi::{Capabilities, Style};
use geometry::{Bounded, Point, Size};
use std::fmt::Debug;
use std::io::{self, Write};
use thiserror::Error;

pub struct Renderer<W> {
    /// Where extended graphemes live.
    pub arena: Arena,
    /// The front (screen model) and back (next frame) buffers.
    pub buffer: DoubleBuffer,
    /// Diffs front against back and detects scrolling.
    pub presenter: Presenter,
    /// Turns the presented diff into bytes on `W`.
    pub encoder: Encoder<W>,
}

impl<W: Write> Renderer<W> {
    /// A new renderer writing frames to `out`, at `size`.
    pub fn new(size: Size, out: W) -> Self {
        let mut encoder = Encoder::new(out);
        encoder.resize(size);

        Self {
            arena: Arena::new(),
            buffer: DoubleBuffer::new(size.width, size.height),
            presenter: Presenter::new(),
            encoder,
        }
    }

    pub fn with_capabilities(mut self, capabilities: Capabilities) -> Self {
        self.presenter.set_capabilities(capabilities);
        self.encoder.set_capabilities(capabilities);
        self
    }

    pub fn set_capabilities(&mut self, capabilities: Capabilities) {
        self.presenter.set_capabilities(capabilities);
        self.encoder.set_capabilities(capabilities);
    }

    pub fn paint(&mut self, target: &mut impl Target) -> Result<(), RenderError> {
        self.buffer.back.clear();

        target.paint(&mut Painter::new(&mut BufferSurface::new(
            &mut self.buffer.back,
            &mut self.arena,
        )))
    }

    pub fn frame(&mut self) -> Result<(), RenderError> {
        self.encoder.encode(
            self.presenter
                .present(&mut self.buffer.front, &self.buffer.back),
            &self.arena,
        )?;
        self.encoder.flush()?;
        self.buffer.swap();
        Ok(())
    }

    /// Switches the encoder's addressing mode.
    ///
    /// Prefer [`sync`](Self::reconcile) when a solved [`Viewport`] is available:
    /// it also updates the size and anchor and invalidates the screen model.
    pub fn switch(&mut self, mode: ViewportMode) {
        self.encoder.switch(mode);
    }

    /// Resizes the buffers and the encoder's viewport size.
    ///
    /// Prefer [`sync`](Self::reconcile) when a solved [`Viewport`] is available.
    pub fn resize(&mut self, bounds: Size) {
        self.buffer.resize(bounds);
        self.encoder.resize(bounds);
    }

    /// Moves the encoder's origin to the viewport's solved top-left corner.
    ///
    /// For an inline band that is one row below the cursor, not the cursor
    /// itself; pass [`Viewport::origin`], not the anchor the viewport was
    /// built from.
    pub fn reanchor(&mut self, origin: Point) {
        self.encoder.reanchor(origin)
    }
    /// Force a full repaint on the next frame.
    ///
    /// The terminal may have changed underneath (terminal resize, mode
    /// switch, a crash in between frames) — the next present diffs
    /// against an empty screen and redraws everything.
    pub fn invalidate(&mut self) -> Result<(), RenderError> {
        self.buffer.invalidate();
        self.encoder.invalidate()?;
        Ok(())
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
    /// A widget failed to measure itself.
    #[error("measure failed")]
    Measure,
    /// A widget failed to lay out.
    #[error("layout failed")]
    Layout,
    /// A widget failed to paint.
    #[error("drawing context error")]
    Paint(#[from] PainterError),

    /// The encoder refused a render command.
    #[error("encoder error")]
    Encode,
    /// The frame could not be written to the terminal.
    #[error("I/O error")]
    Io(#[from] io::Error),
    /// Something else went wrong.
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn sync_resizes_and_anchors_to_an_inline_viewport() {
        let mut renderer = Renderer::new(Size::new(80, 24), Cursor::new(Vec::new()));
        let viewport = Viewport::Inline(5)
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(0, 10));

        renderer.switch(viewport.mode());
        renderer.resize(viewport.size());
        renderer.reanchor(viewport.origin());

        assert_eq!(renderer.buffer.front.size(), Size::new(80, 5));
        assert_eq!(renderer.buffer.back.size(), Size::new(80, 5));
        assert_eq!(renderer.encoder.size(), Size::new(80, 5));
        // `viewport.origin()` is the already-solved top-left of the band, one
        // row below the cursor's `with_origin(0, 10)`.
        assert_eq!(renderer.encoder.origin(), Point::new(0, 11));
        assert_eq!(renderer.encoder.mode(), ViewportMode::Inline(Some(5)));
    }

    #[test]
    fn painted_cells_survive_into_the_encoded_frame() {
        // Regression: `frame` used to clear `back` *after* `paint`, so every
        // frame was encoded blank.
        let mut renderer = Renderer::new(Size::new(4, 1), Cursor::new(Vec::new()));
        renderer
            .paint(&mut crate::Immediate(|ctx: &mut Painter| {
                ctx.put(Point::ZERO, 'x')?;
                Ok(())
            }))
            .unwrap();
        renderer.frame().unwrap();

        let bytes = renderer.encoder.get_ref().get_ref();
        assert!(
            bytes.windows(1).any(|window| window == b"x"),
            "the painted cell must be encoded, got {:?}",
            String::from_utf8_lossy(bytes)
        );
    }
}
