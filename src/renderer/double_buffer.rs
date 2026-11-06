use crate::Buffer;
use geometry::{Bounded, Bounds, Point, Rect, Size};

/// A double-buffered [`Buffer`]. The front holds the last rendered frame
/// (what the terminal is assumed to be showing); the back is where the next
/// frame is painted. Call [`swap`](Self::swap) after the frame has been
/// applied to the terminal.
#[derive(Debug, Clone, Default)]
pub struct DoubleBuffer {
    pub front: Buffer,
    pub back: Buffer,
}

impl DoubleBuffer {
    /// A double buffer with both sides at `width × height`, all blank.
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            front: Buffer::new(width, height),
            back: Buffer::new(width, height),
        }
    }

    /// Make the painted back buffer the new screen model.
    ///
    /// Call this only after the frame has been applied to the terminal.
    pub fn swap(&mut self) {
        std::mem::swap(&mut self.front, &mut self.back);
    }

    /// Resize both buffers to `size`.
    ///
    /// Note that resizing does **not** [`invalidate`](Self::invalidate) — a
    /// caller that wants the next frame to repaint everything must do that
    /// explicitly, as [`Renderer::resize`](crate::Renderer::resize) does.
    pub fn resize(&mut self, size: Size) {
        self.front.resize(size);
        self.back.resize(size);
    }

    /// Forget what the terminal shows: the front buffer is cleared, so the
    /// next present diffs against an empty screen and repaints everything.
    pub fn invalidate(&mut self) {
        self.front.clear();
    }

    /// Clear both buffers.
    pub fn clear(&mut self) {
        self.front.clear();
        self.back.clear();
    }
}

impl Bounded<u16> for DoubleBuffer {
    fn min_x(&self) -> u16 {
        Bounded::min_x(&self.back)
    }

    fn min_y(&self) -> u16 {
        Bounded::min_y(&self.back)
    }

    fn max_x(&self) -> u16 {
        Bounded::max_x(&self.back)
    }

    fn max_y(&self) -> u16 {
        Bounded::max_y(&self.back)
    }

    #[inline]
    fn min(&self) -> Point<u16> {
        Bounded::min(&self.back)
    }

    #[inline]
    fn max(&self) -> Point<u16> {
        Bounded::max(&self.back)
    }

    #[inline]
    fn width(&self) -> u16 {
        Bounded::width(&self.back)
    }

    #[inline]
    fn height(&self) -> u16 {
        Bounded::height(&self.back)
    }

    /// The number of cells the bounds cover.
    #[inline]
    fn area(&self) -> usize {
        Bounded::area(&self.back)
    }

    #[inline]
    fn is_degenerate(&self) -> bool {
        Bounded::is_degenerate(&self.back)
    }

    #[inline]
    fn rect(&self) -> Rect<u16> {
        Bounded::rect(&self.back)
    }

    #[inline]
    fn bounds(&self) -> Bounds<u16> {
        Bounded::bounds(&self.back)
    }

    #[inline]
    fn origin(&self) -> Point<u16> {
        Bounded::origin(&self.back)
    }

    #[inline]
    fn size(&self) -> Size<u16> {
        Bounded::size(&self.back)
    }
}
