use std::io::Write;

use geometry::Size;

use crate::{Graphemes};

use super::{Draw, Encoder, Geometry, Layer, Presenter, Renderer, Result, Mode, Tracked};

/// Control messages. `Resize` and `Fit` mean the same thing here as they do
/// on [`Geometry`] — if a verb means something different one layer down, it
/// is the wrong name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Resize(Size),
    SetMode(Mode),
    Redraw,
    Quit,
}

/// Owns the frame pipeline and the only [`Tracked`] state in the system.
///
/// ```text
/// Program ──► Renderer ──► Presenter ──► Encoder ──► tty
/// control     compose       diff         bytes
/// ```
///
/// Geometry is *desired state*: re-derived every frame and passed down by
/// reference, never mirrored into the stages. Each stage keeps only its own
/// *front state* — what it believes the terminal currently shows.
pub struct Program<D: Draw, W: Write> {
    pub geometry: Tracked<Geometry>,
    pub renderer: Renderer<D>,
    pub presenter: Presenter,
    pub encoder: Encoder<W>,
    pub arena: Graphemes,
}

impl<D: Draw, W: Write> Program<D, W> {
    /// A fullscreen program with a single full-viewport layer. Zero-sized
    /// until the first [`resize`](Self::resize).
    pub fn new(draw: D, write: W) -> Self {
        Self {
            geometry: Tracked::default(),
            renderer: Renderer::new(draw),
            presenter: Presenter::new(),
            encoder: Encoder::new(write),
            arena: Graphemes::new(),
        }
    }

    /// Exogenous: the terminal changed.
    pub fn resize(&mut self, size: Size) -> bool {
        self.geometry.resize(size)
    }

    pub fn set_mode(&mut self, mode: Mode) -> bool {
        self.geometry.set_mode(mode)
    }

    pub fn with_mode(mut self, mode: Mode) -> Self {
        self.set_mode(mode);
        self
    }
    
    /// Drops the screen model so the next frame repaints in full.
    pub fn invalidate(&mut self) {
        self.renderer.buffer.front.clear();
        self.encoder.invalidate();
    }

    /// Returns `false` on [`Command::Quit`].
    pub fn apply(&mut self, command: Command) -> bool {
        match command {
            Command::Resize(size) => {
                self.resize(size);
            }
            Command::SetMode(mode) => {
                self.set_mode(mode);
            }
            Command::Redraw => self.invalidate(),
            Command::Quit => return false,
        }
        true
    }

    /// One frame, end to end.
    ///
    /// `measure → fit → re-read` is the inline feedback loop: the content
    /// measures itself, the solver folds that into the viewport, and every
    /// stage after that reads the same settled geometry.
    /// [`Geometry::solve`] is idempotent, so it settles in one pass.
    ///
    /// The probe runs in **every** mode, not just inline. Only inline feeds it
    /// into the viewport, but every mode needs `Layer::intrinsic` refreshed —
    /// gating the probe on the mode would leave an `Auto` axis resolving
    /// against a stale measurement in fullscreen. It costs one taffy pass
    /// which the compose-time layout would pay anyway as a cache hit.
    pub fn frame(&mut self) -> Result<()> {
        let measured = self.renderer.measure(self.geometry.get())?;
        self.geometry.fit(measured);
        debug_assert!(
            !self.geometry.solve(),
            "solve must settle in one pass or the frame loop oscillates"
        );

        let geometry = *self.geometry.get();
        let change = self.geometry.change();

        self.renderer.compose(&geometry, change, &mut self.arena)?;

        let commands = self
            .presenter
            .present(&self.renderer.buffer.front, &self.renderer.buffer.back);
        self.encoder
            .encode(commands, &geometry, change, &self.arena)?;
        self.encoder.flush()?;

        // Only after the bytes are out: the front buffer now models the
        // screen, and the geometry we just rendered becomes the baseline.
        // Deliberately not a `Drop` guard — it would fire on the error path
        // too, and "we told the terminal something we didn't" is the worst
        // class of bug here.
        self.renderer.buffer.swap();
        self.geometry.commit();
        Ok(())
    }
}
