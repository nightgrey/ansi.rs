//! The frame driver: one value holding the session, the geometry and the stages.

use crate::{BufferSurface, Content, RenderError, Renderer, Viewport, ViewportMode};
use ansi::{Capabilities, CursorPosition, Kitty, Mode, Write as _};
use geometry::{Bounded, Size};
use number::SaturatingAdd;
use std::io;
use std::io::Write;
use terminal::{Session, SessionOptions, TtyOps};
use thiserror::Error;
use utils::Delta;

/// The app: an exclusive terminal session, the solved [`Viewport`], the
/// [`Renderer`] and the [`Content`] painted into it, in one value.
///
/// # Frame
///
/// [`render`](Self::render) is measure → solve → compose → present:
///
/// 1. [`Content::measure`] under [`Viewport::spacing`];
/// 2. [`Viewport::fit`] with the measured size;
/// 3. [`Renderer::reconcile`], so the buffers and the encoder describe it;
/// 4. [`Content::paint`] into the back buffer;
/// 5. [`Renderer::render`], which diffs the buffers and writes the frame.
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
pub struct App<T: Content, W: Write> {
    /// The viewport geometry, tracked so consumers can see what changed
    /// between committed frames.
    pub viewport: Delta<Viewport>,
    /// The renderer: back buffer, arena and encoder.
    pub renderer: Renderer<W>,
    /// The exclusive terminal session the app owns.
    pub session: Session,
    /// The content painted each frame.
    pub content: T,
}

impl<T: Content, W: Write> App<T, W> {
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
        options: impl Into<Option<AppOptions>>,
    ) -> Result<Self, AppError> {
        let AppOptions {
            viewport,
            session,
            capabilities,
        } = options.into().unwrap_or_default();

        if viewport.is_inline() && session.is_set(Mode::AlternateScreen) {
            return Err(AppError::AlternateInline);
        }

        let mut session = Session::try_new(session)?;
        let window = session.try_size()?;

        let viewport = Viewport::new(viewport)
            .with_window(window)
            .with_origin(session.try_cursor_position()?);

        // The renderer detects capabilities from the environment; an explicit
        // set (e.g. from a terminal query) overrides it.
        let mut renderer = Renderer::new(window, out).with_capabilities(capabilities);

        Ok(Self {
            viewport: Delta::new(viewport),
            renderer,
            session,
            content,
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

    /// Paints one frame: measure the content, solve the viewport, reconcile
    /// the renderer with it, paint the back buffer and flush the diff.
    ///
    /// # Errors
    ///
    /// Returns the content's own error when measuring or painting fails, and
    /// [`RenderError::Io`] when the frame cannot be written. A failed frame
    /// leaves the screen model describing what the terminal last received, so
    /// the next frame diffs against the truth.
    pub fn render(&mut self) -> Result<(), RenderError> {
        // `measure` is the input to `fit`: an inline band shrink-wraps to the
        // height the content reports, capped by the mode (`Inline(max_rows)`)
        // and by the rows below the anchor. Fullscreen and fixed ignore it.
        let measured = self.content.measure(self.viewport.spacing())?;
        self.viewport.fit(measured);

        // Resize/anchor before painting, so the surface the content draws into
        // and the encoder's addressing model already describe this frame.
        self.renderer.reconcile(&self.viewport)?;

        {
            let mut surface =
                BufferSurface::new(&mut self.renderer.buffer.back, &mut self.renderer.arena);
            self.content.paint(&mut surface)?;
        }

        self.renderer.render()?;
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
            }
            ViewportMode::Inline(_) => {
                // A band belongs on the main screen, beside the scrollback.
                // The cursor is read *after* leaving, because that is where the
                // shell left it and therefore where the band has to go.
                let on_alternate = self.session.is_set(Mode::AlternateScreen);
                self.session.exit_alternate_screen()?;
                let cursor = self.session.try_cursor_position()?;

                self.viewport.switch(mode);
                self.viewport.reanchor(cursor);

                // The anchor newline can scroll the screen by one, and the
                // encoder still describes the *previous* mode's origin
                // (usually (0, 0) on the alternate screen). Reconciling here
                // re-anchors it first, so the invalidation erases from the new
                // band origin down instead of wiping the main screen from the
                // top.
                self.renderer.reconcile(&self.viewport)?;
            }
            ViewportMode::Fixed(_) => {
                self.session.enter_alternate_screen()?;

                let session = &mut self.session;
                let cursor = session.try_cursor_position()?;
                self.viewport.switch(mode);
                self.viewport.reanchor(cursor);
            }
        }

        Ok(())
    }

    /// Updates the terminal size the viewport solves against.
    ///
    /// Call this from the `Resize` event. An inline band keeps its top row and
    /// is clamped into the new window; the next [`render`](Self::render)
    /// re-measures at the new width and repaints the live area. Rows above the
    /// band belong to the scrollback and are never touched
    /// (`notes/frame-log.md`).
    ///
    /// # Errors
    ///
    /// Nothing on the inline path can fail today; the signature is kept because
    /// re-anchoring the live window will query the cursor again.
    pub fn resize(&mut self, terminal: Size) -> Result<(), AppError> {
        if self.viewport.size() == terminal {
            return Ok(());
        }

        match self.viewport.mode() {
            ViewportMode::Fullscreen | ViewportMode::Fixed(_) => self.viewport.resize(terminal),
            ViewportMode::Inline(_) => {
                // No rows are reserved and the terminal is not written: the
                // band keeps its top and grows (or shrinks) by painting, and
                // the renderer's own reconcile repaints the live area at the
                // new size.
                self.viewport.resize(terminal);
            }
        }

        Ok(())
    }

    /// Updates the size the content measured to.
    ///
    /// [`render`](Self::render) does this itself; the setter is for callers
    /// that need to inspect the solved viewport before painting.
    pub fn fit(&mut self, size: impl Into<Option<Size>>) {
        self.viewport.fit(size);
    }

    /// Leaves the cursor after an inline band instead of in the middle of it.
    ///
    /// On the alternate screen the terminal restores the cursor on teardown;
    /// an inline band owns space on the main screen, so the prompt has to
    /// start below the band.
    fn park_cursor(&mut self) {
        if !self.viewport.mode().is_inline() {
            return;
        }

        let terminal = self.viewport.size();
        // An unmeasured band painted nothing, so it has no rows to skip.
        let height = self
            .viewport
            .content()
            .map_or(0, |_| self.viewport.height());
        let below = self
            .viewport
            .origin()
            .y
            .saturating_add(height)
            .min(terminal.height);

        let _ = if below < terminal.height {
            self.session.write_escape(CursorPosition(0, below))
        } else {
            // The band already reaches the bottom: a newline scrolls one row
            // and leaves the prompt at the new last row.
            self.session.write_all(b"\r\n")
        };
        let _ = self.session.flush();
    }
}

impl<T: Content, W: Write> Drop for App<T, W> {
    fn drop(&mut self) {
        self.park_cursor();
    }
}

/// Construction options for [`App::new`].
///
/// Every field falls back to a default. [`AppOptions::new`] and
/// [`AppOptions::default`] are the same: a [`ViewportMode::Fullscreen`] viewport
/// with the standard [`SessionOptions`].
#[derive(Debug, Clone, Default)]
pub struct AppOptions {
    viewport: ViewportMode,
    session: SessionOptions,
    capabilities: Capabilities,
}

impl AppOptions {
    pub fn empty() -> Self {
        Self {
            viewport: ViewportMode::Fullscreen,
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
        self.viewport = viewport;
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

/// What can go wrong while constructing or driving an [`App`].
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
