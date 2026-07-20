use crate::{
    Available, BufferDrawingContext, Document, DoubleBuffer, EncoderOptions,
    Graphemes, Presenter, Space,
};
use geometry::{Bounded, Size};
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
    /// `Some(rows)` = inline mode: the frame is a `rows`-tall region
    /// growing at the prompt instead of a full screen. `size` stays the
    /// *terminal* viewport — the layout width and the height cap — while
    /// the buffers and the presenter track the content height.
    inline: Option<u16>,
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
            inline: None,
        }
    }

    /// An *inline* runtime: frames render at the cursor on the primary
    /// screen and the region's height follows the content (a document
    /// derives it from layout each frame; immediate mode sets it via
    /// [`set_content_height`](Runtime::<Canvas, W>::set_content_height)),
    /// capped by the terminal height. `width`/`height` are the terminal's;
    /// the region starts one row tall — the row the cursor is on.
    ///
    /// Pair with `EncoderOptions { relative_cursor: true, alt_screen:
    /// false }` (see [`with_options`](Self::with_options)): inline rows
    /// have no absolute addresses. `Program` wires all of this from
    /// `SessionOptions`.
    pub fn inline(width: u16, height: u16, writer: W) -> Self {
        Self {
            size: Size::new(width, height),
            buffer: DoubleBuffer::new(width, 1),
            arena: Graphemes::new(),
            presenter: Presenter::new(width, 1, writer),
            invalidated: true,
            context: Context::new(),
            inline: Some(1),
        }
    }

    #[must_use]
    pub fn is_inline(&self) -> bool {
        self.inline.is_some()
    }

    /// The size frames are actually rendered at: the viewport for a
    /// fullscreen runtime, `terminal width × content height` for an
    /// inline one.
    #[must_use]
    pub fn content_size(&self) -> Size {
        match self.inline {
            Some(rows) => Size::new(self.size.width, rows),
            None => self.size,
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

    pub fn buffer(&self) -> &DoubleBuffer {
        &self.buffer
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

    /// Fits the inline region to `rows` of content: the presenter erases
    /// abandoned rows when shrinking and keeps its pen/created-rows state
    /// (see [`Presenter::set_content_height`]); the buffers resize
    /// content-preserving — rows gained are blank, which is exactly what
    /// the terminal's freshly created rows will be.
    fn fit_content(&mut self, rows: u16) -> io::Result<()> {
        if self.inline == Some(rows) {
            return Ok(());
        }
        self.presenter.set_content_height(rows, &self.arena)?;
        self.buffer.resize(self.size.width, rows);
        self.inline = Some(rows);
        Ok(())
    }

    /// Ends an inline session's output: parks the cursor on a fresh line
    /// below the content, so whatever follows (the shell prompt) starts
    /// under the UI instead of over it. The rendered content stays in the
    /// scrollback. A no-op for fullscreen runtimes — `Program` calls this
    /// unconditionally on drop.
    pub fn finish(&mut self) -> io::Result<()> {
        match self.inline {
            Some(_) => self.presenter.finish(&self.arena),
            None => Ok(()),
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        if self.size.width == width && self.size.height == height {
            return;
        }
        let width_changed = self.size.width != width;
        self.size.width = width;
        self.size.height = height;

        match self.inline {
            Some(rows) => {
                // Inline: `size` is only the width + the cap. A width
                // change reflows the terminal under us — clean slate,
                // repaint from a re-anchored origin (artifacts are
                // possible, as in every inline TUI; the reference accepts
                // the same). A height change only matters if the cap now
                // cuts into the content.
                if width_changed || rows > height {
                    let rows = rows.min(height).max(1);
                    self.inline = Some(rows);
                    self.buffer.resize(width, rows);
                    // `resize_inline`, not `resize`: the pen row must
                    // survive — it is the only anchor to the region origin
                    // (no absolute addressing inline). Forgetting it
                    // re-defined the origin at the cursor's row (the region
                    // *bottom*) on every resize event, stacking a stale
                    // copy of the region per event. It also schedules the
                    // origin-anchored ED that gives the repaint a blank
                    // slate.
                    self.presenter.fit_content(width, rows);
                    self.invalidate();
                }
            }
            None => {
                self.buffer.resize(width, height);
                self.presenter.resize(width, height);
                self.invalidate();
            }
        }
    }

    /// Resets everything to the post-construction state: empty content,
    /// blank buffers, presenter state forgotten.
    pub fn clear(&mut self) {
        self.context.clear();
        self.buffer.clear();
        // Both buffers are blank now — no cell references the arena, so its
        // interned clusters can be reclaimed too.
        self.arena.clear();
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

    /// Paints the laid-out document into the back buffer, from blank.
    pub fn paint(&mut self) -> io::Result<()> {
        // The document is the frame's single source of truth — start from
        // blank cells. After the swap the back buffer holds the frame from
        // *two* frames ago; painting over it leaves residue wherever the
        // document covers fewer cells than it did then (caught by an
        // inline PTY run: a shrinking span left its old tail on screen).
        self.buffer.back.clear();
        self.context.prepare_paint();
        self.context
            .paint(&mut BufferDrawingContext::new(
                &mut self.buffer.back,
                &mut self.arena,
            ))
            .map_err(Into::into)
    }

    /// One full frame: layout → paint → present. Inline runtimes let the
    /// content decide the height: the document is laid out against an
    /// indefinite vertical constraint — where the default 100% root
    /// resolves to auto, i.e. shrink-wrap — the root's computed height is
    /// read back (capped by the terminal), and the region grows or
    /// shrinks to fit before painting.
    pub fn render(&mut self) -> io::Result<()> {
        self.validation();
        if self.is_inline() {
            self.context
                .compute_layout(Space::new(u32::from(self.size.width), Available::Max));
            let rows = self
                .context
                .get_layout_computation(self.context.root())
                .unwrap()
                .max_y()
                .clamp(1, self.size.height);
            self.fit_content(rows)?;
        } else {
            self.compute_layout();
        }
        self.paint()?;
        self.present()
    }
}

impl<W: io::Write> Runtime<Canvas, W> {
    /// Sets an inline region's height in rows — immediate mode has no
    /// layout to derive it from, so the app declares it before drawing.
    /// Clamped to the terminal height; ignored by fullscreen runtimes.
    pub fn set_content_height(&mut self, rows: u16) -> io::Result<()> {
        if self.is_inline() {
            self.fit_content(rows.clamp(1, self.size.height))?;
        }
        Ok(())
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Element;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone, Default)]
    struct Sink(Rc<RefCell<Vec<u8>>>);

    impl Sink {
        fn take(&self) -> String {
            String::from_utf8(std::mem::take(&mut self.0.borrow_mut())).unwrap()
        }
    }

    impl io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The configuration `Program` wires for an inline session.
    fn inline_runtime(width: u16, height: u16) -> (Runtime<Document<'static>, Sink>, Sink) {
        let sink = Sink::default();
        let runtime = Runtime::inline(width, height, sink.clone()).with_options(EncoderOptions {
            relative_cursor: true,
            ..EncoderOptions::default()
        });
        (runtime, sink)
    }

    #[test]
    fn inline_height_follows_the_content() {
        let (mut runtime, sink) = inline_runtime(10, 6);
        let body = runtime.document_mut().insert(Element::Span("one\ntwo"));

        // The default 100% root shrink-wraps against the indefinite
        // vertical constraint: two hard-broken lines ⇒ a 2-row region,
        // anchored with CR (no absolute addressing in inline mode).
        runtime.render().unwrap();
        assert_eq!(runtime.content_size(), Size::new(10, 2));
        let first = sink.take();
        assert!(first.contains("one") && first.contains("two"), "{first:?}");
        assert!(first.contains('\r'), "inline anchors with CR: {first:?}");

        // Growing: the region follows, new rows are created and painted.
        runtime
            .document_mut()
            .set(body, Element::Span("one\ntwo\nthree\nfour"));
        runtime.render().unwrap();
        assert_eq!(runtime.content_size(), Size::new(10, 4));
        let grown = sink.take();
        assert!(
            grown.contains("three") && grown.contains("four"),
            "{grown:?}"
        );

        // Shrinking: the abandoned rows are erased (ED below the new
        // bottom — the reference's partialClear).
        runtime.document_mut().set(body, Element::Span("one"));
        runtime.render().unwrap();
        assert_eq!(runtime.content_size(), Size::new(10, 1));
        assert!(sink.take().contains("\x1b[J"));
    }

    #[test]
    fn inline_height_caps_at_the_terminal() {
        let (mut runtime, _sink) = inline_runtime(10, 3);
        runtime
            .document_mut()
            .insert(Element::Span("a\nb\nc\nd\ne"));
        runtime.render().unwrap();
        assert_eq!(runtime.content_size(), Size::new(10, 3));
    }

    #[test]
    fn fullscreen_finish_is_a_noop() {
        let sink = Sink::default();
        let mut runtime: Runtime<Canvas, Sink> = Runtime::new(4, 2, sink.clone());
        runtime.render().unwrap();
        sink.take();
        runtime.finish().unwrap();
        assert_eq!(sink.take(), "");
    }

    #[test]
    fn canvas_inline_sets_its_own_height() {
        let sink = Sink::default();
        let mut runtime: Runtime<Canvas, Sink> =
            Runtime::inline(6, 8, sink.clone()).with_options(EncoderOptions {
                relative_cursor: true,
                ..EncoderOptions::default()
            });
        runtime.set_content_height(3).unwrap();
        assert_eq!(runtime.content_size(), Size::new(6, 3));
        runtime.render().unwrap();
        // Clamped by the terminal height.
        runtime.set_content_height(20).unwrap();
        assert_eq!(runtime.content_size(), Size::new(6, 8));
    }
}
