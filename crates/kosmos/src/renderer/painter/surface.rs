use crate::{
   IntoSources, PainterError,
    Source,
};
use ansi::Style;
use geometry::{Point, Rect};
use std::ops::Range;

pub trait Surface {
    /// The bounded region of this surface, if known.
    ///
    /// Returns `None` for unbounded surfaces (e.g., a recording surface).
    fn bounds(&self) -> Option<Rect> {
        None
    }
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
        text: impl IntoSources,
        style: Option<Style>,
    ) -> Result<(), PainterError>;
}
impl<S: Surface> Surface for &mut S {
    fn fill(&mut self, rect: Rect, grapheme: impl Source, style: Option<Style>) -> Result<(), PainterError> {
        (S::fill(self, rect, grapheme, style))
    }

    fn put(&mut self, position: Point, grapheme: impl Source, style: Option<Style>) -> Result<(), PainterError> {
        (S::put(self, position, grapheme, style))
    }

    fn text(&mut self, position: Range<Point>, text: impl IntoSources, style: Option<Style>) -> Result<(), PainterError> {
        (S::text(self, position, text, style))
    }
}
