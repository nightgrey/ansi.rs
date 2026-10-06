use crate::{PaintError, Source, Sources};
use ansi::Style;
use geometry::{Point, Rect};
use std::ops::Range;

pub trait PaintSurface {
    /// The bounded region of this surface.
    fn bounds(&self) -> Rect;
    /// Fill a rectangle with the given grapheme and style.
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PaintError>;
    /// Place one grapheme at the given position.
    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PaintError>;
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
    ) -> Result<(), PaintError>;
}

/// A mutable reference to a surface is itself a surface.
///
/// This is what lets a [`Painter`](super::Painter) be reborrowed for nested
/// drawing: `Painter<&mut S>` satisfies the same bound as `Painter<S>`, so the
/// same drawing methods are available no matter how deep the borrow nests.
impl<T: PaintSurface + ?Sized> PaintSurface for &mut T {
    fn bounds(&self) -> Rect {
        (**self).bounds()
    }
    fn fill(
        &mut self,
        rect: Rect,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PaintError> {
        (**self).fill(rect, grapheme, style)
    }
    fn put(
        &mut self,
        position: Point,
        grapheme: impl Source,
        style: Option<Style>,
    ) -> Result<(), PaintError> {
        (**self).put(position, grapheme, style)
    }
    fn text(
        &mut self,
        position: Range<Point>,
        text: impl Sources,
        style: Option<Style>,
    ) -> Result<(), PaintError> {
        (**self).text(position, text, style)
    }
}
