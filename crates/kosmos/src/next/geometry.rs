use ::geometry::{Bounds, Point, Size};
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub mode: ViewportMode,
    pub terminal: Size,  // exogenous, from resize
    pub content:  Size,  // endogenous, from measure
    pub scroll:   Point,     // offset into content
    pub viewport: Bounds,
}

impl Geometry {
    pub fn resize(&mut self, terminal: Size) -> bool { self.solve() }
    pub fn fit(&mut self, content: Size) -> bool {  self.solve() }
    pub fn set_mode(&mut self, mode: ViewportMode) -> bool { self.solve() }

    fn solve(&mut self) -> bool {
        let next = match self.mode {
            ViewportMode::Fullscreen => Bounds::from(self.terminal),
            ViewportMode::Inline(height) => Bounds {
                origin: self.viewport.origin,
                size: Size {
                    width: self.terminal.width,
                    height: self.content.height
                        .min(height)
                        .min(self.terminal.height),
                },
            },
        };
        std::mem::replace(&mut self.viewport, next) != next
    }
}

