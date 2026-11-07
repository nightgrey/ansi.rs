use crate::{
    Arena, BufferSurface, Cell, DoubleBuffer, Grapheme, PainterError, ViewportState, ViewportMode,
};
use crate::{Encoder, Presenter, Scroll};
use ansi::{Capabilities, Style};
use geometry::{Bounded, Point, Size};
use std::fmt::Debug;
use std::io::{self, Write};
use thiserror::Error;

/// The full rendering pipeline: paint into a double-buffered screen,
/// present the diff, and encode it to a writer.
///
/// Owns the three stages — the [`DoubleBuffer`] you paint into, the
/// [`Presenter`] that diffs it, and the [`Encoder<W>`] that turns the
/// diff into terminal bytes — plus the [`Arena`] that extended graphemes
/// resolve against.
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

    /// Present the back buffer and write the frame to the terminal.
    ///
    /// Diffs the back buffer against the front, encodes the result to
    /// `out`, flushes, and only then swaps the buffers — so a write
    /// failure leaves the screen model still describing what the
    /// terminal actually shows.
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

        encoder.encode(presenter.present(&mut buffer.front, &buffer.back), &arena)?;
        encoder.flush()?;
        // Only after the bytes are out: `front` now models the screen.
        buffer.swap();

        Ok(())
    }

    /// Reconciles the buffers and the encoder with a solved viewport.
    ///
    /// Call this after the viewport has been solved and before painting, so
    /// the surface the content paints into and the encoder's addressing model
    /// both describe the frame that is about to be composed.
    pub fn reconcile(&mut self, viewport: &ViewportState) -> Result<(), RenderError> {
        // Updates mode, size and anchor first: `invalidate` addresses through
        // the anchor, so it has to be current before anything is written.
        let invalidated = self.encoder.reconcile(viewport);
        let resized = self.buffer.back.size() != viewport.size();

        if resized {
            self.buffer.resize(viewport.size());
        }

        if invalidated || resized {
            self.buffer.invalidate();
            self.encoder.invalidate()?;
        }

        Ok(())
    }

    /// Switches the encoder's addressing mode.
    ///
    /// Prefer [`sync`](Self::reconcile) when a solved [`ViewportState`] is available:
    /// it also updates the size and anchor and invalidates the screen model.
    pub fn switch(&mut self, mode: ViewportMode) {
        self.encoder.switch(mode);
    }

    /// Resizes the buffers and the encoder's viewport size.
    ///
    /// Prefer [`sync`](Self::reconcile) when a solved [`ViewportState`] is available.
    pub fn resize(&mut self, bounds: Size) {
        self.buffer.resize(bounds);
        self.encoder.resize(bounds);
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
        let viewport = ViewportState::Inline(5)
            .with_window(Size::new(80, 24))
            .with_origin(Point::new(0, 10));

        renderer.reconcile(&viewport).unwrap();

        assert_eq!(renderer.buffer.front.size(), Size::new(80, 5));
        assert_eq!(renderer.buffer.back.size(), Size::new(80, 5));
        assert_eq!(renderer.encoder.size(), Size::new(80, 5));
        assert_eq!(renderer.encoder.origin(), Point::new(0, 10));
        assert_eq!(renderer.encoder.mode(), ViewportMode::Inline(Some(5)));
    }
}
