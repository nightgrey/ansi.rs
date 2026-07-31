use geometry::{Bounded, Bounds, Point, Size};
use utils::bitflags;

use crate::{Available, Space};

use super::{Screen, Tracked};

/// The solved frame geometry.
///
/// > **Mode is policy. Geometry is the solved result.**
///
/// `viewport` is never assigned from outside: every mutator writes one of the
/// *inputs* (`mode`, `external`, `internal`) and re-runs [`solve`](Self::solve).
/// Downstream stages read the solved viewport and never re-derive it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Geometry {
    /// Layout policy.
    pub mode: Screen,
    /// Exogenous constraint: the terminal changed under us (SIGWINCH).
    pub external: Size,
    /// Endogenous constraint: the content measured itself.
    pub internal: Size,
    /// Solved. See [`solve`](Self::solve).
    viewport: Bounds,
}

impl Geometry {
    #[must_use]
    pub fn new(mode: Screen, external: Size) -> Self {
        let mut geometry = Self {
            mode,
            external,
            ..Self::default()
        };
        geometry.solve();
        geometry
    }

    /// The solved viewport, in screen coordinates.
    #[must_use]
    pub fn viewport(&self) -> Bounds {
        self.viewport
    }

    /// The size frames are rendered at — the buffer size.
    #[must_use]
    pub fn size(&self) -> Size {
        self.viewport.size
    }

    /// The constraint content is measured under.
    ///
    /// The one mode branch on the layout side: fullscreen is definite on both
    /// axes; inline leaves the vertical indefinite, which is what makes the
    /// content shrink-wrap and report a height worth [`fit`](Self::fit)ting.
    #[must_use]
    pub fn space(&self) -> Space {
        match self.mode {
            Screen::Fullscreen => Space::new(self.external.width, self.external.height),
            Screen::Inline { .. } => Space::new(self.external.width, Available::Max),
        }
    }

    /// Exogenous: the terminal resized.
    pub fn resize(&mut self, external: Size) -> bool {
        self.external = external;
        self.solve()
    }

    /// Endogenous: the content measured itself.
    pub fn fit(&mut self, internal: Size) -> bool {
        self.internal = internal;
        self.solve()
    }

    pub fn set_mode(&mut self, mode: Screen) -> bool {
        self.mode = mode;
        self.solve()
    }

    /// Recomputes `viewport` from the inputs. Reports whether it moved.
    ///
    /// Idempotent: solving twice with the same inputs yields the same
    /// viewport, which is what lets `measure → fit → compose` settle in one
    /// pass instead of iterating.
    pub fn solve(&mut self) -> bool {
        let next = match self.mode {
            Screen::Fullscreen => Bounds::new(Point::ZERO, self.external),
            // The inline region keeps its anchor — only the height follows
            // the content, capped by the mode and by the terminal.
            Screen::Inline { max_rows } => Bounds::new(
                self.viewport.origin,
                Size::new(
                    self.external.width,
                    self.internal.height.min(max_rows).min(self.external.height),
                ),
            ),
        };
        std::mem::replace(&mut self.viewport, next) != next
    }
}

impl Bounded<u16> for Geometry {
    fn min_x(&self) -> u16 {
        self.viewport.min_x()
    }
    fn min_y(&self) -> u16 {
        self.viewport.min_y()
    }
    fn max_x(&self) -> u16 {
        self.viewport.max_x()
    }
    fn max_y(&self) -> u16 {
        self.viewport.max_y()
    }
}

impl Tracked<Geometry> {
    /// Which parts of the geometry moved since the last commit.
    ///
    /// `changed() -> bool` is too coarse: each flag maps to a different
    /// downstream action, and collapsing them costs a full repaint on every
    /// inline scroll.
    pub fn change(&self) -> Change {
        let (previous, current) = (self.previous(), self.get());
        let mut change = Change::empty();

        if previous.mode != current.mode {
            change |= Change::Mode;
        }
        if previous.external != current.external {
            change |= Change::External;
        }
        if previous.internal != current.internal {
            change |= Change::Internal;
        }
        if previous.viewport.size != current.viewport.size {
            change |= Change::Extent;
        }
        if previous.viewport.origin != current.viewport.origin {
            change |= Change::Origin;
        }

        change
    }
}

bitflags! {
    /// Flag positions, not values — see [`utils::bitflags`].
    pub struct Change(u8) {
        /// The screen policy switched. Everything downstream is invalid.
        Mode     = 0,
        /// The terminal resized.
        External = 1,
        /// The content re-measured.
        Internal = 2,
        /// `viewport.size` moved: the buffers reallocate, everything repaints.
        Extent   = 3,
        /// `viewport.origin` moved: the encoder re-anchors and, on its own,
        /// emits *nothing* — the cells are still correct where they are.
        Origin   = 4,
    }
}

impl Change {
    /// The parts that invalidate the screen model: the front buffer and the
    /// encoder's cursor belief must both be dropped.
    pub const INVALIDATES: Self =
        Self::from_bits_retained(Self::Mode.into_inner() | Self::Extent.into_inner());

    /// Whether the terminal's contents can still be believed.
    #[must_use]
    pub fn invalidates(self) -> bool {
        self.intersects(Self::INVALIDATES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracked(mode: Screen, external: Size) -> Tracked<Geometry> {
        Tracked::new(Geometry::new(mode, external))
    }

    #[test]
    fn fullscreen_viewport_is_the_terminal() {
        let mut geometry = Geometry::new(Screen::Fullscreen, Size::new(80, 24));
        assert_eq!(geometry.size(), Size::new(80, 24));

        // Content never moves a fullscreen viewport.
        assert!(!geometry.fit(Size::new(10, 3)));
        assert_eq!(geometry.size(), Size::new(80, 24));

        assert!(geometry.resize(Size::new(100, 30)));
        assert_eq!(geometry.size(), Size::new(100, 30));
    }

    #[test]
    fn inline_height_follows_content_between_zero_and_the_caps() {
        let mut geometry = Geometry::new(Screen::Inline { max_rows: 5 }, Size::new(80, 24));
        assert_eq!(geometry.size(), Size::new(80, 0));

        assert!(geometry.fit(Size::new(20, 3)));
        assert_eq!(geometry.size(), Size::new(80, 3), "follows the content");

        assert!(geometry.fit(Size::new(20, 9)));
        assert_eq!(geometry.size(), Size::new(80, 5), "capped by the mode");

        geometry.resize(Size::new(80, 2));
        assert_eq!(geometry.size(), Size::new(80, 2), "capped by the terminal");
    }

    #[test]
    fn solve_is_idempotent() {
        let mut geometry = Geometry::new(Screen::Inline { max_rows: 5 }, Size::new(80, 24));
        geometry.fit(Size::new(20, 3));
        // measure → fit → re-read settles in one pass; a second solve with
        // the same inputs must be a no-op or the frame loop would oscillate.
        assert!(!geometry.solve());
        assert!(!geometry.fit(Size::new(20, 3)));
    }

    #[test]
    fn change_separates_extent_from_origin() {
        let mut geometry = tracked(Screen::Inline { max_rows: 8 }, Size::new(80, 24));
        assert!(geometry.change().is_empty(), "nothing has happened yet");

        geometry.fit(Size::new(20, 3));
        let change = geometry.change();
        assert!(change.contains(Change::Internal | Change::Extent));
        assert!(!change.contains(Change::Origin));
        assert!(change.invalidates());
        geometry.commit();

        // The band scrolled: the anchor is stale, the cells are not.
        // Extent-clean + Origin-dirty is the case that pays for the flags —
        // the encoder re-anchors and emits nothing.
        geometry.edit().viewport.origin = Point::new(0, 4);
        let change = geometry.change();
        assert_eq!(change, Change::Origin);
        assert!(!change.contains(Change::Extent));
        assert!(!change.invalidates(), "an anchor shift is not a repaint");
    }

    #[test]
    fn commit_clears_the_change() {
        let mut geometry = tracked(Screen::Fullscreen, Size::new(80, 24));
        geometry.resize(Size::new(100, 30));
        assert!(!geometry.change().is_empty());
        geometry.commit();
        assert!(geometry.change().is_empty());
    }

    #[test]
    fn space_leaves_the_inline_axis_indefinite() {
        let fullscreen = Geometry::new(Screen::Fullscreen, Size::new(80, 24));
        assert_eq!(fullscreen.space(), Space::new(80u16, 24u16));

        let inline = Geometry::new(Screen::Inline { max_rows: 5 }, Size::new(80, 24));
        assert_eq!(
            inline.space(),
            Space::new(Available::Value(80), Available::Max)
        );
    }
}
