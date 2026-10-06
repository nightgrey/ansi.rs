use crate::content::Content;
use crate::{Diff, ScreenContext, Surface};
use crate::{Mode, RenderError, Renderer, Screen, Spacing};
use geometry::{Bounded, Size};
use std::io;
use std::io::Write;
use terminal::ops::TerminalOps;
use terminal::{Session, SessionOptions};
use thiserror::Error;
use number::Max;
use utils::Delta;

#[derive(Debug)]
pub struct App<T: Content, W: Write> {
    pub screen: Delta<Screen>,
    pub renderer: Renderer<W>,
    pub session: Session,
    pub content: T,
}

impl<T: Content, W: Write> App<T, W> {
    /// Creates the app: an exclusive terminal session, the geometry, the
    /// renderer, and the arena — or the error that prevented it.
    pub fn new(content: T, out: W, options: AppOptions) -> Result<Self, AppError> {
        let session = Session::try_new(options.session.unwrap_or_default())?;
        let size = options
            .size
            .unwrap_or_else(|| session.size().unwrap_or_default());
        let mode = options.mode.unwrap_or_default();
        Ok(Self {
            screen: Delta::from(Screen::new(size, mode)),
            renderer: Renderer::new(out, size),
            session,
            content,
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
        self.content
            .measure(self.screen.spacing())?;
        Ok(())
    }

    pub fn render(&mut self) -> Result<(), RenderError> {
        // `measure` is the input to `fit`: an inline band shrink-wraps to the
        // height the content reports, and fullscreen simply ignores it.
        let measured = self.content.measure(self.screen.spacing())?;
        self.screen.fit(measured);

        // Solve the viewport, then make the buffers match it before painting so
        // the surface the content draws into is already the right size.
        {
            let screen = ScreenContext::from(&self.screen);
            if screen.diff(Diff::Mode | Diff::Size) {
                self.renderer.resize(screen.size())
            }
        }

        {
            // Borrow the paint target once. `Renderer::render` needs the whole
            // renderer, so the surface must not outlive this block.
            let Renderer { buffer, arena, .. } = &mut self.renderer;
            let mut surface = Surface::new(&mut buffer.back, arena);
            self.content.paint(&mut surface)?;
        }

        self.renderer.render()?;
        self.screen.commit();
        Ok(())
    }

    pub fn content_mut(&mut self) -> &mut T {
        &mut self.content
    }
}


#[derive(Debug, Clone, Default)]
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
