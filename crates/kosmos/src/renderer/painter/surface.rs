use std::ops::Range;
use ansi::Style;
use geometry::{Point, Rect};
use crate::{Source, IntoSources, Grapheme};
use super::PainterError;

pub trait Surface {
    fn bounds(&self) -> Option<Rect> {
        None
    }
    fn fill(&mut self, rect: Rect, grapheme: impl Source, style: Option<Style>) -> Result<(), PainterError>;
    fn put(&mut self, position: Point, grapheme: impl Source, style: Option<Style>) -> Result<(), PainterError>;
    fn text(&mut self, position: Range<Point>, text: impl IntoSources, style: Option<Style>) -> Result<(), PainterError>;
}

pub trait SurfaceMut: Surface {
}