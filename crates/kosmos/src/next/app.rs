use super::{ChangeSet, Geometry, Mode, RenderError, RenderSource, Renderer};
use crate::next::Canvas;
use crate::{Arena, Document};
use derive_more::{Deref, DerefMut};
use geometry::{Bounded, Point, Size};
use std::io::{Error, Stdout, Write};
use std::ops::Deref;
use terminal::{Session, SessionOptions, Tty};
use thiserror::Error;
use utils::{Delta, Diff};

#[derive(Debug, Clone)]
pub struct AppOptions {
    mode: Option<Mode>,
    size: Option<Size>,
    session: Option<SessionOptions>,
}

impl AppOptions {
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

pub type DocumentApp<'a> = App<Document<'a>, Tty>;
pub type CanvasApp<'a, W> = App<Canvas<'a>, W>;

#[derive(Debug, Deref, DerefMut)]
pub struct App<D: RenderSource, W: Write> {
    #[deref]
    #[deref_mut]
    pub geometry: Delta<Geometry>,
    pub renderer: Renderer<D, W>,
    pub session: Session,
    pub arena: Arena,
}

impl<D: RenderSource> App<D, Stdout> {
    pub fn try_new(source: D, options: AppOptions) -> Result<Self, AppError> {
        Self::try_new_with_out(source, std::io::stdout(), options)
    }

    pub fn new(source: D, options: AppOptions) -> Self {
        Self::try_new(source, options).expect("app creation failed")
    }
}

impl<D: RenderSource, W: Write> App<D, W> {
    pub fn try_new_with_out(source: D, out: W, options: AppOptions) -> Result<Self, AppError> {
        let session = Session::try_new(options.session.unwrap_or_default())?;
        let size = options.size.unwrap_or_default();
        let mode = options.mode.unwrap_or_default();
        Ok(Self {
            geometry: Geometry::new(size, mode).into_delta(),
            renderer: Renderer::new(source, out),
            arena: Arena::new(),
            session,
        })
    }

    pub fn new_with_out(source: D, out: W, options: AppOptions) -> Self {
        Self::try_new_with_out(source, out, options).expect("app creation failed")
    }
    pub fn sized(mut self, size: Size) -> Self {
        self.resize(size);
        self
    }

    pub fn source(&self) -> &D {
        &self.renderer.source()
    }

    pub fn source_mut(&mut self) -> &mut D {
        self.renderer.source_mut()
    }

    /// Exogenous: the terminal changed.
    pub fn resize(&mut self, size: Size) {
        self.geometry.resize(size);
        self.renderer.resize(self.geometry.size());
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.geometry.set_mode(mode);
        self.renderer.resize(self.geometry.size());
    }

    pub fn with_mode(mut self, mode: Mode) -> Self {
        self.set_mode(mode);
        self
    }

    /// Drops the screen model so the next frame repaints in full.
    pub fn invalidate(&mut self) {
        self.renderer.invalidate();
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

    pub fn delta(geometry: &'a mut Delta<Geometry>, arena: &'a mut Arena) -> Self {
        let change_set = geometry.diff();
        Self {
            geometry,
            arena,
            change_set,
        }
    }

    pub fn invalidates(&self) -> bool {
        self.change_set.invalidates()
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

impl Into<std::io::Error> for AppError {
    fn into(self) -> Error {
        std::io::ErrorKind::Other.into()
    }
}
