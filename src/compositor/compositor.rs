use super::Frame;
use crate::{PainterError, Renderer, RendererError, Viewport, ViewportDiff, ViewportMode};
use ansi::{Capabilities, Kitty, Mode, Write as _};
use geometry::{Bounded, Size};
use std::io;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use terminal::{Session, SessionOptions, TtyOps};
use thiserror::Error;
use utils::Delta;
#[derive(Debug)]
pub struct Compositor<W: Write> {
    /// The viewport geometry.
    pub viewport: Delta<Viewport>,
    /// The renderer: back buffer, arena and encoder.
    pub renderer: Renderer<W>,
    /// The terminal session the app owns.
    pub session: Session,

    frame_count: u64,
    frame_instant: Instant,
    redraw: AtomicBool,
}
impl<W: Write> Compositor<W> {
    pub fn new(
        out: W,
        options: impl Into<Option<CompositorOptions>>,
    ) -> Result<Self, CompositorError> {
        let CompositorOptions {
            mode: viewport,
            session,
            capabilities,
        } = options.into().unwrap_or_default();

        if viewport.is_inline() && session.is_set(Mode::AlternateScreen) {
            return Err(CompositorError::AlternateInline);
        }

        let mut session = Session::try_new(session)?;
        let size = session.try_size()?;

        Ok(Self {
            viewport: Delta::new(
                Viewport::new(viewport)
                    .with_size(size)
                    .with_origin(session.try_cursor_position()?),
            ),
            renderer: Renderer::new(size, out).with_capabilities(capabilities),
            session,
            frame_count: 0,
            frame_instant: Instant::now(),
            redraw: AtomicBool::new(true),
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

    pub fn should_redraw(&self) -> bool {
        self.redraw.load(Ordering::Relaxed)
    }

    /// Requests a redraw.
    pub fn request_redraw(&self) -> bool {
        self.redraw.swap(true, Ordering::Relaxed)
    }

    pub fn try_draw<F, E>(&mut self, f: F) -> Result<(), CompositorError>
    where
        F: FnOnce(Frame) -> Result<(), E>,
        E: Into<CompositorError>,
    {
        let diff = self.viewport.diff();

        if diff.contains(ViewportDiff::Mode) {
            self.renderer.switch(self.viewport.mode());
        }

        if diff.contains(ViewportDiff::Size) {
            self.renderer.resize(self.viewport.size());
        }

        if diff.contains(ViewportDiff::Origin) {
            self.renderer.reanchor(self.viewport.origin())
        }

        self.renderer.try_draw(|surface| {
            f(Frame {
                surface,
                delta: self.frame_instant.duration_since(Instant::now()),
                count: self.frame_count,
                bounds: self.viewport.rect(),
            })
            .map_err(Into::into)
        })?;

        self.viewport.commit();

        self.frame_instant = Instant::now();
        self.frame_count = self.frame_count.wrapping_add(1);

        Ok(())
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
    /// Returns [`CompositorError::Query`] when switching to an inline or fixed
    /// viewport and the terminal does not report a cursor position, and
    /// [`CompositorError::Io`] when the terminal cannot be written to. The viewport
    /// keeps its previous mode on error.
    pub fn switch(&mut self, mode: ViewportMode) -> Result<(), CompositorError> {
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
    /// is clamped into the new window; the next [`render`](Self::try_draw)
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
    /// [`render`](Self::try_draw) does this itself; the setter is for callers
    /// that need to inspect the solved viewport before painting.
    pub fn fit(&mut self, size: impl Into<Option<Size>>) {
        self.viewport.fit(size);
    }
}

/// Construction options for [`Compositor::new`].
///
/// Every field falls back to a default. [`CompositorOptions::new`] and
/// [`CompositorOptions::default`] are the same: a [`ViewportMode::Fullscreen`] viewport
/// with the standard [`SessionOptions`].
#[derive(Debug, Clone, Default)]
pub struct CompositorOptions {
    mode: ViewportMode,
    session: SessionOptions,
    capabilities: Capabilities,
}

impl CompositorOptions {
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

/// What can go wrong while constructing or driving an [`Compositor`].
#[derive(Debug, Error)]
pub enum CompositorError {
    /// The frame failed to measure, paint or flush.
    #[error("the frame could not be rendered: {0}")]
    Render(#[from] RendererError),
    /// The terminal could not be opened, sized or written to.
    #[error("terminal I/O failed: {0}")]
    Io(#[from] io::Error),
    #[error("paint failed: {0}")]
    Paint(#[from] PainterError),
    /// The terminal did not answer to a query, like a cursor position request.
    #[error("alternate screen + inline viewport is incompatible")]
    AlternateInline,
}

impl From<CompositorError> for io::Error {
    fn from(value: CompositorError) -> Self {
        match value {
            CompositorError::Io(error) => error,
            // Keep the message: a caller that only speaks `io::Error` would
            // otherwise lose why the frame failed. `AppError` itself is not
            // `Send + Sync` (the painter error is not), so the message is
            // carried over as text.
            other => io::Error::other(other.to_string()),
        }
    }
}

impl Into<RendererError> for CompositorError {
    fn into(self) -> RendererError {
        RendererError::Other
    }
}
