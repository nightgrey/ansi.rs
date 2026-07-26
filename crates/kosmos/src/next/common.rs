use ansi::Style;
use geometry::Point;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CursorState {
    pub point: Option<Point>,
    pub style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewportMode {
    Fullscreen,
    Inline(u16),
}