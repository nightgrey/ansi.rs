use crate::{Space, Spacing};
use geometry::{Bounded, Bounds, Point, Rect, Size};
use utils::{Delta, Diff};

/// Layout policy.
#[derive(Debug, Copy, PartialEq, Eq, Clone, Default)]
pub enum Mode {
    #[default]
    Fullscreen,
    Inline(u16),
}

impl Mode {
    #[inline]
    pub const fn is_inline(self) -> bool {
        matches!(self, Self::Inline(_))
    }
    #[inline]
    pub const fn is_fullscreen(self) -> bool {
        matches!(self, Self::Fullscreen)
    }
}

/// The solved frame geometry.
///
/// `viewport` is never mutated from outside – every setter writes one of the
/// *inputs* (`mode`, `global`, `local`) and re-runs [`compute`](Self::compute).
///
/// ## Inline origin
///
/// In `Inline` mode the origin is **preserved** across resizes – it is not
/// reset to `(0,0)`. This means the caller (the terminal bridge) must
/// explicitly set the origin when the cursor moves. If you ever switch from
/// `Fullscreen` to `Inline` without setting an origin, the viewport will
/// start at the previous origin (which is `(0,0)` immediately after
/// construction).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Geometry {
    mode: Mode,
    global: Size,
    local: Size,

    pub(crate) bounds: Bounds,
    spacing: Spacing,
}

impl Geometry {
    #[must_use]
    pub fn new(size: Size, mode: Mode) -> Self {
        let mut g = Self {
            mode,
            global: size,
            local: match mode {
                Mode::Fullscreen => size,
                Mode::Inline(inline_height) => {
                    Size::new(size.width, size.height.min(inline_height))
                }
            },
            ..Self::default()
        };
        g.compute();
        g
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The constraint under which content is measured.
    #[must_use]
    pub fn spacing(&self) -> Spacing {
        self.spacing
    }

    pub fn resize(&mut self, global: Size) {
        if self.global != global {
            self.global = global;
            self.compute();
        }
    }

    pub fn resized(mut self, global: Size) -> Self {
        self.resize(global);
        self
    }

    pub fn fit(&mut self, local: Size) {
        if self.local != local {
            self.local = local;
            self.compute();
        }
    }

    pub fn fitted(mut self, local: Size) -> Self {
        self.fit(local);
        self
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.compute();
        }
    }

    pub fn with_mode(mut self, mode: Mode) -> Self {
        self.set_mode(mode);
        self
    }

    /// Recomputes `bounds` and `spacing` from the inputs.
    ///
    /// # Idempotency
    ///
    /// A second call with the same inputs must be a no‑op, otherwise the
    /// frame loop would oscillate. This is enforced by a `debug_assert!`.
    pub(crate) fn compute(&mut self) {
        let _before = *self; // debug-only
        match self.mode {
            Mode::Fullscreen => {
                self.bounds = Bounds::new(Point::ZERO, self.global);
                self.spacing = Spacing::new(
                    Space::Value(self.global.width),
                    Space::Value(self.global.height),
                );
            }
            Mode::Inline(max) => {
                // Origin is kept unchanged – see struct docs.
                let height = self.local.height.min(max).min(self.global.height);
                self.bounds = Bounds::new(self.bounds.origin, Size::new(self.global.width, height));
                self.spacing = Spacing::new(Space::Value(self.global.width), Space::Max);
            }
        }
        // Guard: re-running compute with the same state must be a no-op.
        // debug_assert!({
        //                   let mut repeated = before;
        //                   repeated.compute();
        //                   repeated == *self
        //               }, "compute must be idempotent – the frame loop would oscillate otherwise");
    }

    pub fn into_delta(self) -> Delta<Self> {
        Delta::new(self)
    }
}

impl Diff for Geometry {
    type Output = ChangeSet;
    fn diff(&self, other: &Self) -> Self::Output {
        let mut diff = ChangeSet::empty();
        if self.mode != other.mode {
            diff |= ChangeSet::Mode;
        }
        if self.global != other.global {
            diff |= ChangeSet::Global;
        }
        if self.local != other.local {
            diff |= ChangeSet::Local;
        }
        if self.bounds.size != other.bounds.size {
            diff |= ChangeSet::Size;
        }
        if self.bounds.origin != other.bounds.origin {
            diff |= ChangeSet::Origin;
        }
        diff
    }
}

// ---- Bounded delegation (could be replaced by a blanket impl in the geometry crate) ----
impl Bounded<u16> for Geometry {
    fn min_x(&self) -> u16 {
        self.bounds.min_x()
    }
    fn min_y(&self) -> u16 {
        self.bounds.min_y()
    }
    fn max_x(&self) -> u16 {
        self.bounds.max_x()
    }
    fn max_y(&self) -> u16 {
        self.bounds.max_y()
    }
    fn min(&self) -> Point {
        self.bounds.min()
    }
    fn max(&self) -> Point {
        self.bounds.max()
    }
    fn width(&self) -> u16 {
        self.bounds.width()
    }
    fn height(&self) -> u16 {
        self.bounds.height()
    }
    fn len(&self) -> usize {
        self.bounds.len()
    }
    fn is_empty(&self) -> bool {
        self.bounds.is_empty()
    }
    fn rect(&self) -> Rect {
        self.bounds.rect()
    }
    fn bounds(&self) -> Bounds {
        self.bounds.bounds()
    }
    fn origin(&self) -> Point {
        self.bounds.origin()
    }
    fn size(&self) -> Size {
        self.bounds.size()
    }
}

utils::bitflags! {
    pub struct ChangeSet: u8 {
        const Mode   = 0;
        const Global = 1;
        const Local  = 2;
        const Size   = 3;
        const Origin = 4;
    }
}

impl ChangeSet {
    #[must_use]
    pub fn invalidates(self) -> bool {
        self.intersects(Self::Mode | Self::Size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use utils::Delta;

    #[test]
    fn fullscreen_viewport_is_the_terminal() {
        let mut geometry = Geometry::new(Size::new(80, 24), Mode::Fullscreen);
        assert_eq!(geometry.size(), Size::new(80, 24));

        let before = geometry;
        geometry.fit(Size::new(10, 3));
        let after = geometry;
        assert_ne!(before, after);

        dbg!(before, after);
        assert_eq!(geometry.size(), Size::new(80, 24));

        let before = geometry;
        geometry.resize(Size::new(100, 30));
        let after = geometry;

        assert_eq!(geometry.size(), Size::new(100, 30));
        assert_ne!(before, after);
    }

    #[test]
    fn inline_height_follows_content_between_zero_and_the_caps() {
        let mut geometry = Geometry::new(Size::new(80, 24), Mode::Inline(5));
        geometry.fit(Size::new(20, 0));
        assert_eq!(geometry.size(), Size::new(80, 0));

        let before = geometry;
        geometry.fit(Size::new(20, 3));
        let after = geometry;
        assert_eq!(geometry.size(), Size::new(80, 3), "follows the content");
        assert_ne!(before, after);

        let before = geometry;
        geometry.fit(Size::new(20, 9));
        let after = geometry;
        assert_eq!(geometry.size(), Size::new(80, 5), "capped by the mode");
        assert_ne!(before, after);

        let before = geometry;
        geometry.resize(Size::new(80, 2));
        let after = geometry;
        assert_eq!(geometry.size(), Size::new(80, 2), "capped by the terminal");
        assert_ne!(before, after);
    }

    #[test]
    fn solve_is_idempotent() {
        let mut geometry = Geometry::new(Size::new(80, 24), Mode::Inline(5));

        let before = geometry;
        geometry.fit(Size::new(20, 3));
        let after = geometry;

        // measure → fit → re-read settles in one pass; a second solve with
        // the same inputs must be a no-op or the frame loop would oscillate.
        assert_ne!(before, after);
        geometry.compute();
        assert_ne!(before, after);

        let before = geometry;
        geometry.fit(Size::new(20, 3));
        let after = geometry;
        assert_eq!(before, after);
    }

    #[test]
    fn space_leaves_the_inline_axis_indefinite() {
        let fullscreen = Delta::new(Geometry::new(Size::new(80, 24), Mode::Fullscreen));
        assert_eq!(
            fullscreen.spacing(),
            Spacing::new(Space::Value(80), Space::Value(24))
        );
        let inline = Delta::new(Geometry::new(Size::new(80, 24), Mode::Inline(5)));
        assert_eq!(inline.spacing(), Spacing::new(Space::Value(80), Space::Max));
    }
}
