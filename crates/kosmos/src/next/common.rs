use derive_more::{Deref, DerefMut};
use ansi::Style;
use geometry::Point;

#[derive(Debug, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
pub struct CursorState {
    #[deref]
    #[deref_mut]
    pub point: Option<Point>,
    pub style: Style,
}
impl CursorState {
    pub fn move_to(&mut self, to: Point) {
        self.point = Some(to);
    }
    
    pub fn clear(&mut self) {
        self.point = None;
        self.style = Style::None;
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Fullscreen,
    Inline(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    #[default]
    Absolute,
    Relative,
    Inline,
}