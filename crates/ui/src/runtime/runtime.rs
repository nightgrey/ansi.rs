use crate::{BufferDrawingContext, Document, DoubleBuffer, EncoderOptions, Graphemes, Presenter};
use geometry::Size;
use std::io;

/// The state a [`Runtime`] retains for its content between frames — not the
/// drawing context, which is a per-frame borrow of the runtime's own buffer
/// and arena and therefore can never be stored inside it.
pub trait RuntimeContext {
    fn new() -> Self;
    /// Resets to the post-construction state.
    fn clear(&mut self);
    /// Drops any cached layout so the next frame recomputes from scratch.
    fn invalidate(&mut self);
}

/// Immediate mode: nothing is retained between frames. Callers draw
/// straight into the back buffer via [`Runtime::context`].
pub struct Canvas;

impl RuntimeContext for Canvas {
    fn new() -> Self {
        Canvas
    }
    fn clear(&mut self) {}
    fn invalidate(&mut self) {}
}

impl RuntimeContext for Document<'_> {
    fn new() -> Self {
        Document::new()
    }
    fn clear(&mut self) {
        Document::clear(self);
    }
    fn invalidate(&mut self) {
        Document::invalidate(self);
    }
}

pub type CanvasRuntime<W> = Runtime<Canvas, W>;
pub type DocumentRuntime<'a, W> = Runtime<Document<'a>, W>;

/// Owns the frame pipeline: content (a retained [`Document`] or an
/// immediate-mode [`Canvas`]) → `Buffer` (painted cells) → `Presenter`
/// (diffed escape codes on the wire).
///
/// The Runtime is the single owner of the viewport size. The document may
/// lay out smaller than the viewport (it shrink-wraps unless the root is
/// sized); the buffers and the presenter always stay viewport-sized.
pub struct Runtime<Context: RuntimeContext, W: io::Write> {
    context: Context,
    presenter: Presenter<W>,
    size: Size,
    buffer: DoubleBuffer,
    arena: Graphemes,
    invalidated: bool,
}

impl<Context: RuntimeContext, W: io::Write> Runtime<Context, W> {
    pub fn new(width: u16, height: u16, writer: W) -> Self {
        Self {
            size: Size::new(width, height),
            buffer: DoubleBuffer::new(width, height),
            arena: Graphemes::new(),
            presenter: Presenter::new(width, height, writer),
            invalidated: true,
            context: Context::new(),
        }
    }

    /// Presenter/encoder tuning — terminal capabilities, alt-screen and
    /// inline-mode knobs. The session layer decides these (e.g. from
    /// `$TERM`); the runtime just passes them through.
    pub fn with_options(mut self, options: EncoderOptions) -> Self {
        self.presenter = self.presenter.with_options(options);
        self
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// Diffs the back buffer against the front, writes the frame to the
    /// terminal, and swaps — afterwards the front holds what is on screen.
    pub fn present(&mut self) -> io::Result<()> {
        self.presenter
            .present(&mut self.buffer.front, &self.buffer.back, &self.arena)?;
        self.buffer.swap();
        Ok(())
    }

    /// Queues `text` above the session's rows — scrollback history, written
    /// in front of the next presented frame and then no longer managed.
    /// Inline sessions only; a no-op under the alt screen. See
    /// [`Presenter::insert_above`].
    pub fn insert_above(&mut self, text: &str) {
        self.presenter.insert_above(text);
    }

    /// Forces a full relayout and redraw on the next [`render`](Self::render).
    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }

    fn validation(&mut self) {
        if self.invalidated {
            self.context.invalidate();
            self.buffer.front.clear();
            self.invalidated = false;
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        if self.size.width != width || self.size.height != height {
            self.size.width = width;
            self.size.height = height;
            self.buffer.resize(width, height);
            self.presenter.resize(width, height);
            self.invalidate();
        }
    }

    /// Resets everything to the post-construction state: empty content,
    /// blank buffers, presenter state forgotten.
    pub fn clear(&mut self) {
        self.context.clear();
        self.buffer.clear();
        self.presenter.clear();
        self.invalidate();
    }
}

impl<'a, W: io::Write> Runtime<Document<'a>, W> {
    pub fn document(&self) -> &Document<'a> {
        &self.context
    }

    pub fn document_mut(&mut self) -> &mut Document<'a> {
        &mut self.context
    }

    /// Lays out the document against the current viewport size.
    pub fn compute_layout(&mut self) {
        self.context.compute_layout(self.size);
    }

    /// Paints the laid-out document into the back buffer.
    pub fn paint(&mut self) -> io::Result<()> {
        self.context.paint(&mut BufferDrawingContext::new(
            &mut self.buffer.back,
            &mut self.arena,
        ))
    }

    /// One full frame: layout → paint → present.
    pub fn render(&mut self) -> io::Result<()> {
        self.validation();
        self.compute_layout();
        self.paint()?;
        self.present()
    }
}

impl<W: io::Write> Runtime<Canvas, W> {
    /// A drawing context over the back buffer, valid until the next call
    /// that touches the runtime.
    pub fn context(&mut self) -> BufferDrawingContext<'_> {
        BufferDrawingContext::new(&mut self.buffer.back, &mut self.arena)
    }

    /// One full frame: whatever was drawn via [`context`](Self::context),
    /// presented.
    pub fn render(&mut self) -> io::Result<()> {
        self.validation();
        self.present()
    }
}
