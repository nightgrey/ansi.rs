//! The frame driver: one value holding the session, the geometry and the stages.

use crate::{Target, RenderError, Renderer, Viewport, ViewportDiff, ViewportMode};
use ansi::{Capabilities, CursorPosition, Event, Kitty, Mode, Write as _};
use geometry::{Bounded, Point, Size};
use number::SaturatingAdd;
use std::io;
use std::io::Write;
use std::ops::ControlFlow;
use std::time::Instant;
use terminal::{Session, SessionOptions, TtyOps};
use thiserror::Error;
use utils::Delta;

/// The app: an exclusive terminal session, the solved [`Viewport`], the
/// [`Renderer`] and the [`Target`] painted into it, in one value.
///
/// # Frame
///
/// [`render`](Self::frame) is measure → solve → compose → present:
///
/// 1. [`Target::measure`] under [`Viewport::available`];
/// 2. [`Viewport::fit`] with the measured size;
/// 3. [`Renderer::reconcile`], so the buffers and the encoder describe it;
/// 4. [`Target::paint`] into the back buffer;
/// 5. [`Renderer::frame`], which diffs the buffers and writes the frame.
///
/// Everything that changes the geometry — [`switch`](Self::switch),
/// [`resize`](Self::resize), [`fit`](Self::fit) — belongs *between* frames, not
/// during one: the stages assume the viewport is already solved.
///
/// # Dropping
///
/// Dropping the app parks the cursor below an inline band and tears the session
/// down, so the shell prompt lands after the band instead of in the middle of
/// it. On the alternate screen the terminal restores the cursor itself.
#[derive(Debug)]
pub struct Runtime<T: Target, W: Write> {
    /// The viewport geometry.
    pub viewport: Delta<Viewport>,
    /// The renderer: back buffer, arena and encoder.
    pub renderer: Renderer<W>,
    /// The terminal session the app owns.
    pub session: Session,
    /// The content painted each frame.
    pub content: T,
    frame_id: u64,
    last_frame: Instant,
}
impl<T: Target, W: Write> Runtime<T, W> {
    /// Creates the app: an exclusive terminal session, the geometry and the
    /// renderer — or the error that prevented it.
    ///
    /// `out` is usually [`std::io::stdout`], but any [`Write`] works, which is
    /// what makes the pipeline testable against a `Vec<u8>`.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Query`] when an inline or fixed viewport needs the
    /// cursor position and the terminal does not answer, [`AppError::Io`] when
    /// the session cannot be opened or sized, and [`AppError::Render`] when the
    /// renderer cannot be built.
    pub fn new(
        content: T,
        out: W,
        options: impl Into<Option<RuntimeOptions>>,
    ) -> Result<Self, AppError> {
        let RuntimeOptions {
            mode: viewport,
            session,
            capabilities,
        } = options.into().unwrap_or_default();

        if viewport.is_inline() && session.is_set(Mode::AlternateScreen) {
            return Err(AppError::AlternateInline);
        }

        let mut session = Session::try_new(session)?;
        let size = session.try_size()?;

        Ok(Self {
            viewport: Delta::new(Viewport::new(viewport)
                .with_size(size)
                .with_origin(session.try_cursor_position()?)),
            renderer: Renderer::new(size, out).with_capabilities(capabilities),
            session,
            content,
            frame_id: 0,
            last_frame: Instant::now(),
        })
    }

    /// The mode the viewport was last solved under.
    pub fn mode(&self) -> ViewportMode {
        self.viewport.mode()
    }

    /// The terminal size the viewport was last solved against.
    pub fn size(&self) -> Size {
        self.viewport.size()
    }
    pub fn run<F>(&mut self, mut handler: F) -> Result<(), AppError>
    where
        F: FnMut(&mut T, &Event) -> ControlFlow<()>,
    {
        // First frame is unconditional: don't make startup wait 16 ms.
        self.draw()?;

        // Set when a batch fills MAX_BATCH; next iteration uses zero timeout.
        let mut events_pending = false;

        loop {
            // --- draw if requested and budget permits ---
            if self.redraw_requested.load(Ordering::Relaxed)
                && self.last_frame.elapsed() >= FRAME_BUDGET
            {
                self.draw()?;
            }

            // --- how long to wait for input ---
            //  * events_pending: drain buffered events without blocking
            //  * redraw pending: wake at the frame deadline
            //  * otherwise: block until an event arrives
            let timeout = if events_pending {
                Some(Duration::ZERO)
            } else if self.redraw_requested.load(Ordering::Relaxed) {
                Some(FRAME_BUDGET.saturating_sub(self.last_frame.elapsed()))
            } else {
                None
            };

            let first = crate::events::read(timeout)?;

            // --- batch ---
            let mut batch: Vec<Event> = Vec::with_capacity(8);
            if let Some(event) = first {
                batch.push(event);
                while batch.len() < MAX_BATCH {
                    match crate::events::try_read()? {
                        Some(event) => batch.push(event),
                        None => break,
                    }
                }
            }
            events_pending = batch.len() == MAX_BATCH;

            // --- coalesce resize to the last one in the batch ---
            let mut coalesced_resize: Option<Size> = None;
            let mut break_loop = false;

            for event in &batch {
                if let Event::Resize(size) = event {
                    coalesced_resize = Some(*size);
                } else {
                    match handler(&mut self.content, event) {
                        ControlFlow::Continue => {}
                        ControlFlow::Redraw => {
                            self.redraw_requested.store(true, Ordering::Relaxed);
                        }
                        ControlFlow::Break => {
                            break_loop = true;
                            break;
                        }
                    }
                }
            }

            // Applied once, after the batch, so a multi-resize burst
            // costs one viewport update and one repaint.
            if let Some(size) = coalesced_resize {
                self.resize(size);
                self.request_redraw();
            }

            if break_loop {
                break;
            }
        }

        Ok(())
    }

    fn draw(&mut self) -> Result<(), AppError> {
        self.frame()?;                                    // RenderError -> AppError
        self.redraw_requested.store(false, Ordering::Relaxed);
        self.last_frame = Instant::now();
        self.frame_id = self.frame_id.wrapping_add(1);
        Ok(())
    }
    /// Paints one frame: measure the content, solve the viewport, reconcile
    /// the renderer with it, paint the back buffer and flush the diff.
    ///
    /// # Errors
    ///
    /// Returns the content's own error when measuring or painting fails, and
    /// [`RenderError::Io`] when the frame cannot be written. A failed frame
    /// leaves the screen model describing what the terminal last received, so
    /// the next frame diffs against the truth.
    pub fn frame(&mut self) -> Result<(), RenderError> {
        // `measure` is the input to `fit`: an inline band shrink-wraps to the
        // height the content reports, capped by the mode (`Inline(max_rows)`)
        // and by the rows below the anchor. Fullscreen and fixed ignore it.
        let available_space = self.viewport.available();
        self.viewport.fit(self.content.measure(available_space)?);

        let diff = self.viewport.diff();

        if diff.intersects(ViewportDiff::Mode | ViewportDiff::Size) {
            self.renderer.switch(self.viewport.mode());
            self.renderer.resize(self.viewport.size());
            self.renderer.invalidate()?;
        } else if diff.contains(ViewportDiff::Size) {
            self.renderer.resize(self.viewport.size());
        }

        if diff.contains(ViewportDiff::Origin) {
            self.renderer.reanchor(self.viewport.origin())
        }


        self.renderer.paint(&mut self.content)?;
        self.renderer.frame()?;

        self.viewport.commit();

        Ok(())
    }

    /// Forces the next render to repaint everything.
    ///
    /// Use it after something outside the pipeline changed the screen — a
    /// child process wrote to the terminal, the app recovered from a panic, or
    /// the terminal was resized without a
    /// `Event::Resize` reaching the app.
    pub fn invalidate(&mut self) -> Result<(), RenderError> {
        self.renderer.invalidate()
    }

    /// Switches the viewport mode, moving an inline band below the cursor
    /// first.
    ///
    /// The session follows the mode: an inline band moves to the main screen,
    /// and a fullscreen or fixed viewport returns to the alternate screen when
    /// the app was built with one.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Query`] when switching to an inline or fixed
    /// viewport and the terminal does not report a cursor position, and
    /// [`AppError::Io`] when the terminal cannot be written to. The viewport
    /// keeps its previous mode on error.
    pub fn switch(&mut self, mode: ViewportMode) -> Result<(), AppError> {
        if self.viewport.mode() == mode {
            return Ok(());
        }

        match mode {
            ViewportMode::Fullscreen => {
                self.session.enter_alternate_screen()?;
                self.viewport.switch(mode);
                self.viewport.resize(self.session.try_size()?)
            }
            ViewportMode::Inline(_) => {
                self.session.exit_alternate_screen()?;
                self.viewport.switch(mode);
                self.viewport.reanchor(self.session.try_cursor_position()?);
            }
            ViewportMode::Fixed(_) => {
                self.session.enter_alternate_screen()?;
                self.viewport.switch(mode);
                self.viewport.reanchor(self.session.try_cursor_position()?);
            }
        }

        Ok(())
    }

    /// Updates the terminal size the viewport solves against.
    ///
    /// Call this from the `Resize` event. An inline band keeps its top row and
    /// is clamped into the new window; the next [`render`](Self::frame)
    /// re-measures at the new width and repaints the live area. Rows above the
    /// band belong to the scrollback and are never touched
    /// (`notes/frame-log.md`).
    ///
    /// # Errors
    ///
    /// Nothing on the inline path can fail today; the signature is kept because
    /// re-anchoring the live window will query the cursor again.
    pub fn resize(&mut self, size: Size) {
        self.viewport.resize(size);
    }

    /// Updates the size the content measured to.
    ///
    /// [`render`](Self::frame) does this itself; the setter is for callers
    /// that need to inspect the solved viewport before painting.
    pub fn fit(&mut self, size: impl Into<Option<Size>>) {
        self.viewport.fit(size);
    }

}

/// Construction options for [`Runtime::new`].
///
/// Every field falls back to a default. [`RuntimeOptions::new`] and
/// [`RuntimeOptions::default`] are the same: a [`ViewportMode::Fullscreen`] viewport
/// with the standard [`SessionOptions`].
#[derive(Debug, Clone, Default)]
pub struct RuntimeOptions {
    mode: ViewportMode,
    session: SessionOptions,
    capabilities: Capabilities,
}

impl RuntimeOptions {
    pub fn empty() -> Self {
        Self {
            mode: ViewportMode::Fullscreen,
            session: SessionOptions::empty(),
            capabilities: Capabilities::None,
        }
    }

    /// The default options; see the type documentation.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Selects the initial [`ViewportMode`].
    ///
    /// Inline viewports are kept on the main screen: the alternate screen is
    /// disabled for them, since an inline band is meant to sit beside the
    /// scrollback rather than replace it.
    #[must_use]
    pub fn viewport(mut self, viewport: ViewportMode) -> Self {
        self.mode = viewport;
        self
    }

    /// Replaces every session option at once.
    #[must_use]
    pub fn session(mut self, session: SessionOptions) -> Self {
        self.session = session;
        self
    }

    /// Overrides the capabilities the renderer detected from the environment.
    ///
    /// Leave it unset to let the renderer use `Capabilities::env()`; set it
    /// after querying the terminal directly, or in tests that need a fixed
    /// capability set.
    #[must_use]
    pub fn capabilities(mut self, capabilities: Capabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Sets a session mode; see [`SessionOptions::with`].
    #[must_use]
    pub fn mode(mut self, mode: Mode, value: bool) -> Self {
        self.session = self.session.with(mode, value);
        self
    }

    /// Requests kitty keyboard protocol flags; see [`SessionOptions::with_kitty`].
    #[must_use]
    pub fn kitty(mut self, flags: Kitty) -> Self {
        self.session = self.session.with_kitty(flags);
        self
    }

    /// Selects whether the alternate screen is entered (default: set).
    #[must_use]
    pub fn alternate_screen(mut self, value: bool) -> Self {
        self.session = self.session.alternate_screen(value);
        self
    }

    /// Selects whether the text cursor is shown (default: reset, i.e. hidden).
    #[must_use]
    pub fn text_cursor(mut self, value: bool) -> Self {
        self.session = self.session.text_cursor(value);
        self
    }

    /// Enables or disables all mouse-tracking modes, including SGR reporting.
    #[must_use]
    pub fn mouse_tracking(mut self, value: bool) -> Self {
        self.session = self.session.mouse_tracking(value);
        self
    }

    /// Enables or disables focus in/out event reporting.
    #[must_use]
    pub fn focus_tracking(mut self, value: bool) -> Self {
        self.session = self.session.focus_tracking(value);
        self
    }

    /// Enables or disables bracketed paste reporting.
    #[must_use]
    pub fn bracketed_paste(mut self, value: bool) -> Self {
        self.session = self.session.bracketed_paste(value);
        self
    }
}

/// What can go wrong while constructing or driving an [`Runtime`].
#[derive(Debug, Error)]
pub enum AppError {
    /// The frame failed to measure, paint or flush.
    #[error("the frame could not be rendered: {0}")]
    Render(#[from] RenderError),
    /// The terminal could not be opened, sized or written to.
    #[error("terminal I/O failed: {0}")]
    Io(#[from] io::Error),
    /// The terminal did not answer to a query, like a cursor position request.
    #[error("the terminal did not report to a query")]
    Query,
    #[error("alternate screen + inline viewport is incompatible")]
    AlternateInline,
}

impl From<AppError> for io::Error {
    fn from(value: AppError) -> Self {
        match value {
            AppError::Io(error) => error,
            // Keep the message: a caller that only speaks `io::Error` would
            // otherwise lose why the frame failed. `AppError` itself is not
            // `Send + Sync` (the painter error is not), so the message is
            // carried over as text.
            other => io::Error::other(other.to_string()),
        }
    }
}
