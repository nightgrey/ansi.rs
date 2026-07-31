use std::io::Write;

use geometry::Size;

use crate::Graphemes;

use super::{Draw, Encoder, Geometry, Layer, Presenter, Renderer, Result, Screen, Sizing, Tracked};

/// Control messages. `Resize` and `Fit` mean the same thing here as they do
/// on [`Geometry`] — if a verb means something different one layer down, it
/// is the wrong name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Resize(Size),
    SetMode(Screen),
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
    pub fn new(content: D, out: W) -> Self {
        Self::with_renderer(Renderer::new(content), out)
    }

    pub fn with_renderer(renderer: Renderer<D>, out: W) -> Self {
        Self {
            geometry: Tracked::default(),
            renderer,
            presenter: Presenter::new(),
            encoder: Encoder::new(out),
            arena: Graphemes::new(),
        }
    }

    /// An inline program: one layer sized by its content, in a region capped
    /// at `max_rows`. The two halves have to agree — an inline viewport is
    /// solved from a measurement, so its content must be the thing that
    /// measures.
    pub fn inline(content: D, out: W, max_rows: u16) -> Self {
        let renderer =
            Renderer::with_layers(vec![Layer::new(content).with_sizing(Sizing::Intrinsic)]);
        let mut program = Self::with_renderer(renderer, out);
        program.set_mode(Screen::Inline { max_rows });
        program
    }

    pub fn push(&mut self, layer: Layer<D>) -> usize {
        self.renderer.push(layer)
    }

    /// Exogenous: the terminal changed.
    pub fn resize(&mut self, size: Size) -> bool {
        self.geometry.resize(size)
    }

    pub fn set_mode(&mut self, mode: Screen) -> bool {
        self.geometry.set_mode(mode)
    }

    /// Drops the screen model so the next frame repaints in full.
    pub fn redraw(&mut self) {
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
            Command::Redraw => self.redraw(),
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
    pub fn frame(&mut self) -> Result<()> {
        if self.renderer.is_intrinsic() {
            let measured = self.renderer.measure(self.geometry.get())?;
            self.geometry.fit(measured);
            debug_assert!(
                !self.geometry.solve(),
                "solve must settle in one pass or the frame loop oscillates"
            );
        }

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
