use crate::{ScreenContext, RenderContext};
use crate::{Screen, Mode, RenderError, Renderer, Spacing};
use geometry::{Bounded, Size};
use std::io;
use std::io::Write;
use terminal::ops::TerminalOps;
use terminal::{Session, SessionOptions};
use thiserror::Error;
use utils::{Delta};

#[derive(Debug, Clone)]
pub struct AppOptions {
    mode: Option<Mode>,
    size: Option<Size>,
    session: Option<SessionOptions>,
}

impl AppOptions {
    pub fn new() -> Self {
        AppOptions::default()
    }
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    pub fn session(mut self, session: SessionOptions) -> Self {
        self.session = Some(session);
        self
    }
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            mode: None,
            size: None,
            session: None,
        }
    }
}

#[derive(Debug)]
pub struct App<S: AppSource, W: Write> {
    pub screen: Delta<Screen>,
    pub renderer: Renderer<W>,
    pub session: Session,
    pub source: S,
}

impl<S: AppSource, W: Write> App<S, W> {
    /// Creates the app: an exclusive terminal session, the geometry, the
    /// renderer, and the arena — or the error that prevented it.
    pub fn new(source: S, out: W, options: AppOptions) -> Result<Self, AppError> {
        let session = Session::try_new(options.session.unwrap_or_default())?;
        let size = options
            .size
            .unwrap_or_else(|| session.size().unwrap_or_default());
        let mode = options.mode.unwrap_or_default();
        Ok(Self {
            screen: Delta::from(Screen::new(size, mode)),
            renderer: Renderer::new(out, size),
            session,
            source
        })
    }
    /// Exogenous: the terminal changed.
    pub fn resize(&mut self, size: impl Bounded) {
        self.screen.resize(size);
        self.renderer.resize(self.screen.size());
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.screen.set_mode(mode);
        self.renderer.resize(self.screen.size());
    }

    /// Drops the screen model so the next frame repaints in full.
    pub fn invalidate(&mut self) {
        self.renderer.invalidate();
    }

    pub fn measure(&mut self) -> Result<(), RenderError> {
        self.source
            .measure(Spacing::from(self.screen.bounds.size))?;
        Ok(())
    }

    pub fn render(&mut self) -> Result<(), RenderError> {
        self.measure()?;
        self.renderer
            .render(&mut ScreenContext::from(&self.screen))?;
        self.screen.commit();
        Ok(())
    }
}

/// Content that can be measured and painted.
pub trait AppSource {
    /// Called at the beginning of a frame. Default is a no-op.
    fn begin(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        ctx.back().clear();
        Ok(())
    }
    /// The size this content wants under `space`, in cells.
    fn measure(&mut self, ctx: Spacing) -> Result<Size, RenderError>;
    /// Paints this content.
    fn render(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError>;
    /// Called at the end of  a frame. Default is a no-op.
    fn end(&mut self, ctx: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Render error")]
    Render(#[from] RenderError),
    #[error("IO error")]
    Io(#[from] std::io::Error),
}

impl From<AppError> for io::Error {
    fn from(value: AppError) -> Self {
        match value {
            AppError::Io(io) => io,
            _ => io::ErrorKind::Other.into(),
        }
    }
}
