use std::ops::Range;
use ansi::Style;
use geometry::{Point, Rect};
use super::PainterError;

pub trait Surface {
    fn bounds(&self) -> Option<Rect> {
        None
    }
    fn fill(&mut self, rect: Rect, grapheme: char, style: Option<Style>) -> Result<(), PainterError>;
    fn put(&mut self, position: Point, grapheme: char, style: Option<Style>) -> Result<(), PainterError>;
    fn text(&mut self, position: Range<Point>, text: &str, style: Option<Style>) -> Result<(), PainterError>;
}

pub trait SurfaceMut: Surface {
}