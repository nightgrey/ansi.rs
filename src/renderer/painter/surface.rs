use std::ops::Range;
use ansi::Style;
use geometry::{Point, Rect};
use crate::PainterError;
use crate::{Source, Sources};

/// A target to paint into: a region of cells (or a recorded command list)
/// that can be filled, stamped with a single grapheme, or written with a
/// run of text.
///
/// Callers must pass only positions and rectangles that fit inside
/// [`bounds`](Self::rect) — surfaces clip or trust accordingly, and the
/// cell-backed [`Surface`](crate::BufferSurface) does not check.
pub trait PaintSurface {
    /// The bounded region of this surface.
    fn bounds(&self) -> Rect;
    /// Fill a rectangle with the given grapheme and style.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
    /// Place one grapheme at the given position.
    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
    /// Write text across a row range, starting at `position.start`.
    ///
    /// Text is segmented into grapheme clusters, and each cluster is placed
    /// at the next available column. Drawing stops when the range end is
    /// reached or the text is exhausted.
    fn text(
        &mut self,
        position: Range<Point>,
        text: impl Sources,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
}

impl<T: PaintSurface + ?Sized> PaintSurface for &mut T {
    fn bounds(&self) -> Rect {
        (**self).bounds()
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        (**self).fill(rect, grapheme, style)
    }
    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        (**self).put(position, grapheme, style)
    }
    fn text(
        &mut self,
        position: Range<Point>,
        text: impl Sources,
        style: Option<Style>,
    ) -> Result<(), PainterError> {
        (**self).text(position, text, style)
    }
}
