use crate::Arena;
use crate::{ChangeSet, Geometry, Mode, RenderError, RenderSource, Renderer, Spacing};
use ansi::Key::Space;
use derive_more::{Deref, DerefMut};
use geometry::{Bounded, Point, Size};
use std::io;
use std::io::Write;
use std::ops::Deref;
use terminal::ops::TerminalOps;
use terminal::{Session, SessionOptions};
use thiserror::Error;
use utils::{Delta, Diff};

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
pub struct App<D: RenderSource, W: Write> {
    pub geometry: Delta<Geometry>,
    pub renderer: Renderer<D, W>,
    pub session: Session,
    pub arena: Arena,
}

impl<D: RenderSource, W: Write> App<D, W> {
    /// Creates the app: an exclusive terminal session, the geometry, the
    /// renderer, and the arena — or the error that prevented it.
    pub fn new(source: D, out: W, options: AppOptions) -> Result<Self, AppError> {
        let session = Session::try_new(options.session.unwrap_or_default())?;
        let size = options
            .size
            .unwrap_or_else(|| session.size().unwrap_or_default());
        let mode = options.mode.unwrap_or_default();
        Ok(Self {
            geometry: Geometry::new(size, mode).into_delta(),
            renderer: Renderer::new(source, out),
            arena: Arena::new(),
            session,
        })
    }

    pub fn source(&self) -> &D {
        &self.renderer.source()
    }

    pub fn source_mut(&mut self) -> &mut D {
        self.renderer.source_mut()
    }

    /// Exogenous: the terminal changed.
    pub fn resize(&mut self, size: impl Bounded) {
        self.geometry.resize(size);
        self.renderer.resize(self.geometry.size());
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.geometry.set_mode(mode);
        self.renderer.resize(self.geometry.size());
    }

    /// Drops the screen model so the next frame repaints in full.
    pub fn invalidate(&mut self) {
        self.renderer.invalidate();
    }

    pub fn measure(&mut self) -> Result<(), RenderError> {
        self.renderer
            .measure(Spacing::from(self.geometry.bounds.size))?;
        Ok(())
    }
    /// One frame, end to end.
    ///
    /// `measure → fit → re-read` is the inline feedback loop: the content
    /// measures itself, the solver folds that into the viewport, and every
    /// stage after that reads the same settled geometry.
    /// [`Geometry::compute`] is idempotent, so it settles in one pass.
    pub fn frame(&mut self) -> Result<(), RenderError> {
        self.renderer
            .render(&mut FrameContext::new(&mut self.geometry, &mut self.arena))?;

        self.geometry.commit();
        Ok(())
    }
}

impl<D: RenderSource + Default, W: Write + Default> Default for App<D, W> {
    fn default() -> Self {
        Self {
            session: Session::default(),
            geometry: Delta::default(),
            renderer: Renderer::new(D::default(), W::default()),
            arena: Arena::new(),
        }
    }
}

#[derive(Debug)]
pub struct FrameContext<'a> {
    pub geometry: &'a mut Delta<Geometry>,
    pub arena: &'a mut Arena,
    pub change_set: ChangeSet,
}
impl<'a> FrameContext<'a> {
    pub fn new(geometry: &'a mut Delta<Geometry>, arena: &'a mut Arena) -> Self {
        let change_set = geometry.diff();
        Self {
            geometry,
            arena,
            change_set,
        }
    }

    pub fn is_invalid(&self) -> bool {
        self.change_set.is_invalid()
    }
}

impl Deref for FrameContext<'_> {
    type Target = Geometry;
    fn deref(&self) -> &Self::Target {
        &self.geometry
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
