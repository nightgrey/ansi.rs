use crate::{
    Arena, Buffer, GraphemeSource, GraphemeSources, PaintSurface, PainterError, SurfaceRef,
};
use ansi::Style;
use geometry::{Bounded, Point, Rect};
use std::time::Duration;

pub struct Frame<'a> {
    /// The bounds of the viewport
    pub(crate) bounds: Rect,

    /// The surface that is used to draw the current frame
    pub(crate) surface: SurfaceRef<'a>,

    /// The frame count indicating the sequence number of this frame.
    pub(crate) count: u64,

    pub(crate) delta: Duration,
}

impl<'a> Frame<'a> {
    /// Returns the area of the current frame.
    ///
    /// This is guaranteed not to change during rendering, so may be called multiple times.
    ///
    /// If your app listens for a resize event from the backend, ignore that event's dimensions for
    /// calculations performed during the current render callback and use this value instead. It is
    /// the area of the buffer that is actually being rendered for this pass.
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    pub const fn surface(&mut self) -> &mut SurfaceRef<'a> {
        &mut self.surface
    }

    /// Gets the buffer that this `Frame` draws into as a mutable reference.
    ///
    /// This is an escape hatch for direct buffer manipulation.
    pub fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.surface.buffer
    }

    /// Gets the arena that this `Frame` draws into as a mutable reference.
    ///
    /// This is an escape hatch for direct buffer manipulation.
    pub fn arena(&mut self) -> &mut Arena {
        &mut self.surface.arena
    }

    /// Returns the current frame count.
    ///
    /// This method provides access to the frame count, which is a sequence number indicating
    /// how many frames have been rendered up to (but not including) this one. It can be used
    /// for purposes such as animation, performance tracking, or debugging.
    ///
    /// Each time a frame has been rendered, this count is incremented,
    /// providing a consistent way to reference the order and number of frames processed by the
    /// terminal. When count reaches its maximum value (`usize::MAX`), it wraps around to zero.
    ///
    /// This count is particularly useful when dealing with dynamic content or animations where the
    /// state of the display changes over time. By tracking the frame count, developers can
    /// synchronize updates or changes to the content with the rendering process.
    pub const fn count(&self) -> u64 {
        self.count
    }

    pub const fn delta(&self) -> Duration {
        self.delta
    }
}

impl PaintSurface for Frame<'_> {
    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn fill(
        &mut self,
        rect: impl Bounded,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        PaintSurface::fill(&mut self.surface, rect, char, style)
    }

    fn put(
        &mut self,
        position: impl Into<Point>,
        char: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        PaintSurface::put(&mut self.surface, position, char, style)
    }

    fn text(
        &mut self,
        position: impl Into<Point>,
        text: impl GraphemeSources,
        style: impl Into<Option<Style>>,
    ) -> Result<(), PainterError> {
        PaintSurface::text(&mut self.surface, position, text, style)
    }
}
