use ::geometry::{Bounds, Point, Size};
use geometry::{Bounded, SaturatingTranslate, SaturatingTranslateUnsigned, Translate};
use utils::bitflags;
use crate::Extent;
use super::{Screen, Tracked};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Geometry {
    pub mode: Screen,
    /// Exogenous size, e.g. terminal size.
    pub external: Size,
    /// Endogeneous size, from measurement.
    pub internal:  Size,
    /// Offset, e.g. via scrolling.
    pub offset: Point<i16>,
    /// Solved viewport.
    viewport: Bounds,
}

impl Geometry {
    pub fn resize(&mut self, available: Size) -> super::Result<()> {
        self.external = available;
        Ok(())
    }

    pub fn fit(&mut self, content: Extent) -> super::Result<()> {
        Ok(())
    }

    pub fn scroll(&mut self, by: Point<i16>)  -> super::Result<()> {
        self.offset = self.offset.saturating_translate(&by);
        Ok(())
    }

    pub fn set_mode(&mut self, mode: Screen) -> super::Result<()> {
        self.mode = mode;
        Ok(())
    }

    pub fn solve(&mut self) -> super::Result<Bounds > {
        let next = match self.mode {
            Screen::Fullscreen => Bounds::from(self.external),
            Screen::Inline(height) => Bounds {
                origin: self.viewport.origin,
                size: Size {
                    width: self.external.width,
                    height: self.internal.height
                        .min(height)
                        .min(self.external.height),
                },
            },
        };
        std::mem::replace(&mut self.viewport, next) != next;

        Ok(self.viewport)
    }

}
impl Bounded<u16> for Geometry {
    fn min_x(&self) -> u16 { self.viewport.min_x() }
    fn min_y(&self) -> u16 { self.viewport.min_y() }
    fn max_x(&self) -> u16 { self.viewport.max_x()   }
    fn max_y(&self) -> u16 { self.viewport.max_y()   }
}
impl super::Tracked<Geometry> {
    pub fn diff(&self) -> Diff {
        if self.previous.mode == self.current.mode {
            return Diff::None;
        }

        let mut diff = Diff::empty();

        let offset = self.previous.offset != self.current.offset;
        let internal = self.previous.internal != self.current.internal;
        let external = self.previous.external != self.current.external;

        if offset { diff |= Diff::Scroll }
        if internal { diff |= Diff::Resize }
        if external { diff |= Diff::Resize }

        diff
    }
}

bitflags! {
    pub struct Diff(u8) {
        Reset    = 0,
        Resize   = 1,
        Scroll   = 2,
    }
}