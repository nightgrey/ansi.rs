use crate::{Graphemes, Buffer, BufferDrawingContext, Document, Presenter, DoubleBuffer};
use geometry::Size;
use std::io;

/// Owns the frame pipeline: `Document` (what to show) → `Buffer` (painted
/// cells) → `Presenter` (diffed escape codes on the wire).
///
/// The Runtime is the single owner of the viewport size. The document may
/// lay out smaller than the viewport (it shrink-wraps unless the root is
/// sized); the buffers and the presenter always stay viewport-sized.
pub struct DocumentRuntime<'a, W: io::Write> {
    size: Size,
    document: Document<'a>,
    buffer: DoubleBuffer,
    arena: Graphemes,
    presenter: Presenter<W>,
    invalidated: bool,
}

impl<'a, W: io::Write> DocumentRuntime<'a, W> {
    pub fn new(width: u16, height: u16, writer: W) -> Self {
        Self {
            size: Size::new(width, height),
            document: Document::new(),
            buffer: DoubleBuffer::new(width, height),
            arena: Graphemes::new(),
            presenter: Presenter::new(width, height, writer),
            invalidated: true,
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn document(&self) -> &Document<'a> {
        &self.document
    }

    pub fn document_mut(&mut self) -> &mut Document<'a> {
        &mut self.document
    }

    /// Lays out the document against the current viewport size.
    pub fn compute_layout(&mut self) {
        self.document.compute_layout(self.size);
    }

    /// Paints the laid-out document into the back buffer.
    pub fn paint(&mut self) -> io::Result<()> {
        self.document
            .paint(&mut BufferDrawingContext::new(&mut self.buffer.back, &mut self.arena))
    }

    /// Diffs the back buffer against the front, writes the frame to the
    /// terminal, and swaps — afterwards the front holds what is on screen.
    pub fn present(&mut self) -> io::Result<()> {
        self.presenter
            .present(&mut self.buffer.front, &self.buffer.back, &self.arena)?;
        self.buffer.swap();
        Ok(())
    }

    /// One full frame: layout → paint → present.
    pub fn render(&mut self) -> io::Result<()> {
        if self.invalidated {
            self.document.invalidate();
            self.invalidated = false;
        }

        self.compute_layout();
        self.paint()?;
        self.present()
    }

    /// Forces a full relayout on the next [`render`](Self::render).
    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        let size = Size::new(width, height);
        if self.size != size {
            self.size = size;
            self.buffer.resize(width, height);
            self.presenter.resize(width, height);
            self.invalidate();
        }
    }

    /// Resets everything to the post-construction state: empty document,
    /// blank buffers, presenter state forgotten.
    pub fn clear(&mut self) {
        self.document.clear();
        self.buffer.clear();
        self.presenter.clear();
        self.invalidate();
    }
}
