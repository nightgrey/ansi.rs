use super::Damage;
use crate::{DoubleBuffer, PaintSurface};
use geometry::Size;

pub struct Compositor {
    pub buffer: DoubleBuffer,
    pub size: Size,
    pub damage: Damage,
}

impl Compositor {
    /// A double buffer with both sides at `width × height`, all blank.
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            buffer: DoubleBuffer::new(width, height),
            damage: Damage::new(width, height),
            size: Size::new(width, height),
        }
    }

    /// Composite a surface at a position. Clips to viewport bounds.
    pub fn render(&mut self, surface: &impl PaintSurface) {}

    /// Resize both buffers to `size`.
    ///
    /// Note that resizing does **not** [`invalidate`](Self::invalidate) — a
    /// caller that wants the next frame to repaint everything must do that
    /// explicitly, as [`Renderer::resize`](crate::Renderer::resize) does.
    pub fn resize(&mut self, size: Size) {
        if self.size != size {
            self.size = size;
            self.buffer.resize(size);
            self.damage.resize(size);
        }
    }

    /// Forget what the terminal shows: the front buffer is cleared, so the
    /// next present diffs against an empty screen and repaints everything.
    pub fn invalidate(&mut self) {
        self.buffer.front.clear();
    }

    /// Clear both buffers.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}
