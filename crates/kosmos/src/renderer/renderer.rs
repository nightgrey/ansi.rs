use crate::{Arena, BufferSurface, Cell, Painter, PainterError, Surface};
use crate::{Buffer, Grapheme, Spacing};
use crate::{ChangeSet, DoubleBuffer, Encoder, FrameContext, Presenter, Scroll};
use ansi::Style;
use derive_more::{Deref, DerefMut};
use geometry::{Bounded, Point, Size};
use std::fmt::Debug;
use std::io::{self, Cursor, Write};
use thiserror::Error;

/// Owns one frame's worth of machinery: the content, the double buffer it is
/// rasterized into, the diff, and the writer.
///
/// Generic over [`RenderSource`] rather than over a separate "renders commands" trait —
/// those collapsed once `paint` started returning a display list instead of
/// writing cells.
pub struct Renderer<R, W> {
    buffer: DoubleBuffer,
    source: R,

    pub presenter: Presenter,
    pub encoder: Encoder<W>,
}

impl<R: RenderSource, W: Write> Renderer<R, W> {
    pub fn new(source: R, out: W) -> Self {
        Self {
            buffer: DoubleBuffer::new(0, 0),
            source,
            presenter: Presenter::new(),
            encoder: Encoder::new(out),
        }
    }
    pub fn source(&self) -> &R {
        &self.source
    }

    pub fn source_mut(&mut self) -> &mut R {
        &mut self.source
    }

    pub fn front(&self) -> &Buffer {
        &self.buffer.front
    }

    pub fn back(&self) -> &Buffer {
        &self.buffer.back
    }

    pub fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError> {
        self.source.measure(spacing)
    }

    /// One frame, end to end: paint → rasterize → diff → encode → swap.
    pub fn render(&mut self, ctx: &mut FrameContext) -> Result<(), RenderError> {
        // Disjoint field borrows: the display list borrows `source` while the
        // rasterizer writes `buffer`, and both outlive neither.
        let Self {
            buffer,
            source,
            presenter,
            encoder,
        } = self;

        if ctx.change_set.contains(ChangeSet::Size) {
            buffer.resize(ctx.size());
        }
        // A sibling of the size branch, not nested inside it: a mode switch at
        // constant size changes what the terminal is showing just as completely,
        // and nesting meant it never dropped the screen model at all.
        let invalidated = ctx.change_set.is_invalid();
        if invalidated {
            buffer.front.clear();
        }

        // `measure` is also the layout pass — paint reads the boxes it leaves+
        // behind, so skipping it paints an unlaid-out tree, which is to say
        // nothing at all. The measured size is deliberately dropped: feeding it
        // back into the viewport is inline mode's business, and that is being
        // reworked separately.
        source.measure(ctx.spacing())?;

        buffer.back.clear();
        let clip = ctx.rect();
        source.render(&mut RenderCtx {
            painter: Painter::new(&mut BufferSurface {
                buffer: &mut buffer.back,
                arena: ctx.arena,
            }),
            front: &mut buffer.front,
        })?;
        let commands = presenter.present(&mut buffer.front, &buffer.back);
        if invalidated {
            // The ED mirrors the front clear: rows below a shrunk viewport
            // are erased on the wire, not just in the model.
            encoder.encode(
                std::iter::once(&RenderCommand::ClearToEnd).chain(commands),
                ctx,
            )?;
        } else {
            encoder.encode(commands, ctx)?;
        }

        encoder.flush()?;

        // Only after the bytes are out: `front` now models the screen.
        buffer.swap();
        Ok(())
    }

    pub fn resize(&mut self, size: Size) {
        self.buffer.resize(size);
        self.buffer.front.clear();
    }

    pub fn resized(mut self, size: Size) -> Self {
        self.resize(size);
        self
    }

    /// Drops the screen model so the next frame repaints in full.
    pub fn invalidate(&mut self) {
        self.buffer.front.clear();
    }
}

impl<D: RenderSource> Renderer<D, Cursor<Vec<u8>>> {
    pub fn take_last(&mut self) -> String {
        self.encoder.take_last()
    }
}

impl<D: RenderSource + Debug, W: Write + Debug> Debug for Renderer<D, W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("buffer", &self.buffer)
            .field("source", &self.source)
            .field("presenter", &self.presenter)
            .field("encoder", &self.encoder)
            .finish()
    }
}

/// Content that can be measured and painted.
///
/// A full frame lifecycle runs `start()` → `measure()` → `render()` → `finish()`.
/// The default implementations of `start` and `finish` are no-ops.
pub trait RenderSource {
    /// Called before the first frame. Default is a no-op.
    fn start(&mut self) -> Result<(), RenderError> {
        Ok(())
    }
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, space: Spacing) -> Result<Size, RenderError>;
    /// Paints this content.
    fn render(&mut self, painter: &mut RenderCtx) -> Result<(), RenderError>;
    /// Called after the last frame. Default is a no-op.
    fn finish(&mut self) -> Result<(), RenderError> {
        Ok(())
    }
}

/// Drawing context for a [`RenderSource::render`] call.
///
/// Deref'd to a [`Painter`] that draws into the back buffer. The front buffer
/// is accessible via [`Self::front`] for reference during painting.
#[derive(Deref, DerefMut, Debug)]
pub struct RenderCtx<'a> {
    #[deref]
    #[deref_mut]
    painter: Painter<'a, BufferSurface<'a>>,
    front: &'a Buffer,
}
impl RenderCtx<'_> {
    pub fn front(&self) -> &Buffer {
        self.front
    }

    pub fn back_mut(&mut self) -> &mut Buffer {
        self.painter.surface().buffer
    }

    pub fn arena_mut(&mut self) -> &mut Arena {
        self.painter.surface().arena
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
/// One drawing operation, already resolved to absolute cells.
///
/// `Copy` and free of lifetimes on purpose: a recorder reuses one `Vec` across
/// frames, so nothing here may borrow the content it came from. Element text is
/// `Cow<'_, str>` and may be owned, which makes borrowing impossible rather than
/// merely awkward.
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
