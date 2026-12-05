use crate::{Space, Spacing};
use geometry::{Bounded, Bounds, OrdBy, Point, Rect, Size};
use number::{SaturatingAdd, SaturatingSub, Zero};
use utils::Compare;

/// Viewport geometry
///
/// ```
/// use geometry::{Bounded, Point, Size};
/// use kosmos::{Viewport, ViewportMode};
///
/// // An inline band capped at 5 rows, anchored one row below row 9 of an
/// // 80x24 window.
/// let mut viewport = Viewport::Inline(5)
///     .with_size(Size::new(80, 24))
///     .with_origin(Point::new(0, 10));
///
/// // Before the content is measured the band takes the maximum height.
/// assert_eq!(viewport.size(), Size::new(80, 5));
///
/// viewport.fit(Size::new(80, 3));
/// assert_eq!(viewport.size(), Size::new(80, 3));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Viewport {
    /// How the viewport addresses the window
    mode: ViewportMode,
    /// Measured window size
    size: Size,
    /// Measured top left origin
    origin: Point,
    /// Measured content size
    content: Option<Size>,
    /// Computed viewport bounds in screen coordinates
    bounds: Bounds,
}

impl Viewport {
    pub fn new(mode: ViewportMode) -> Self {
        Self {
            mode,
            ..Default::default()
        }
    }
    pub fn Fullscreen() -> Self {
        Self::new(ViewportMode::Fullscreen)
    }

    pub fn Inline(max: impl Into<Option<u16>>) -> Self {
        Self::new(ViewportMode::Inline(max.into()))
    }

    pub fn Fixed(rect: Rect) -> Self {
        Self::new(ViewportMode::Fixed(rect))
    }

    /// The mode the viewport is in.
    pub fn mode(&self) -> ViewportMode {
        self.mode
    }

    pub fn available(&self) -> Spacing {
        match self.mode {
            ViewportMode::Fullscreen => Spacing::new(
                Space::Value(self.size.width),
                Space::Value(self.size.height),
            ),
            ViewportMode::Inline(_max) => Spacing::new(Space::Value(self.width()), Space::Max),
            ViewportMode::Fixed(_) => {
                Spacing::new(Space::Value(self.width()), Space::Value(self.height()))
            }
        }
    }

    pub fn content(&self) -> Option<Size> {
        self.content
    }

    pub fn is_fullscreen(&self) -> bool {
        self.mode.is_fullscreen()
    }

    pub fn is_inline(&self) -> bool {
        self.mode.is_inline()
    }

    pub fn is_fixed(&self) -> bool {
        self.mode.is_fixed()
    }

    pub fn set_mode(&mut self, mode: ViewportMode) -> &mut Self {
        self.mode = mode;
        self
    }

    pub fn set_mode_and_then(&mut self, mode: ViewportMode, f: impl FnOnce()) -> &mut Self {
        if self.mode != mode {
            self.mode = mode;
            f()
        }
        self
    }

    pub fn with_mode(mut self, mode: ViewportMode) -> Self {
        self.switched(mode)
    }

    pub fn set_size(&mut self, size: Size) -> &mut Self {
        self.size = size;
        self
    }

    pub fn set_size_and_then(&mut self, window: Size, f: impl FnOnce()) -> &mut Self {
        if self.size != window {
            self.size = window;
            f()
        }
        self
    }

    pub fn with_size(mut self, window: Size) -> Self {
        self.resized(window)
    }

    pub fn set_origin(&mut self, origin: Point) -> &mut Self {
        self.origin = origin;
        self
    }

    pub fn set_origin_and_then(&mut self, origin: Point, f: impl FnOnce()) -> &mut Self {
        if self.origin != origin {
            self.origin = origin;
            f()
        }
        self
    }

    pub fn with_origin(mut self, origin: Point) -> Self {
        self.reanchored(origin)
    }

    pub fn set_content(&mut self, content: impl Into<Option<Size>>) -> &mut Self {
        self.content = content.into();
        self
    }

    pub fn set_content_and_then(
        &mut self,
        content: impl Into<Option<Size>>,
        f: impl FnOnce(),
    ) -> &mut Self {
        let content: Option<Size> = content.into();
        if self.content != content {
            self.content = content;
            f()
        }
        self
    }

    pub fn with_content(mut self, content: impl Into<Option<Size>>) -> Self {
        self.fitted(content)
    }

    pub fn switch(&mut self, mode: ViewportMode) {
        self.switch_and_then(mode, || {});
    }

    pub fn switch_and_then(&mut self, mode: ViewportMode, f: impl FnOnce()) {
        if self.mode != mode {
            self.mode = mode;
            self.recompute();
            f()
        }
    }

    pub fn switched(mut self, mode: ViewportMode) -> Self {
        self.switch(mode);
        self
    }

    /// Updates the window size and re-solves.
    pub fn resize(&mut self, size: Size) {
        self.resize_and_then(size, || {});
    }

    /// Switches the mode and re-solves.
    pub fn resize_and_then(&mut self, size: Size, f: impl FnOnce()) {
        if self.size != size {
            self.size = size;
            self.recompute();
            f();
        }
    }

    pub fn resized(mut self, size: Size) -> Self {
        self.resize(size);
        self
    }

    pub fn fit(&mut self, content: impl Into<Option<Size>>) {
        self.fit_and_then(content, || {});
    }

    pub fn fit_and_then(&mut self, content: impl Into<Option<Size>>, f: impl FnOnce()) {
        let content = content.into();
        if self.content != content {
            self.content = content;
            self.recompute();
            f()
        }
    }

    pub fn fitted(mut self, content: impl Into<Option<Size>>) -> Self {
        self.fit(content);
        self
    }

    pub fn reanchor(&mut self, origin: Point) {
        self.reanchor_and_then(origin, || {});
    }

    pub fn reanchor_and_then(&mut self, origin: Point, f: impl FnOnce()) {
        if self.origin != origin {
            self.origin = origin;
            self.recompute();
            f()
        }
    }

    pub fn reanchored(mut self, anchor: Point) -> Self {
        self.reanchor(anchor);
        self
    }

    pub fn recompute(&mut self) {
        match self.mode {
            ViewportMode::Fullscreen => {
                self.bounds = Bounds::new(Point::ZERO, self.size);
            }
            ViewportMode::Inline(max) => {
                // The band sits one row below the anchor so the prompt's row
                // stays visible, and is clamped to the window so it never
                // starts off-screen (writing `\r\n` on the last row scrolls
                // the band back into view).
                let origin = Point::new(
                    self.origin.x.min(self.size.width),
                    self.origin
                        .y
                        .saturating_add(1)
                        .min(self.size.height.saturating_sub(1)),
                );

                self.bounds = Bounds::new(
                    origin,
                    Size {
                        width: self.size.width.saturating_sub(origin.x),
                        height: self
                            .content
                            .map(|c| c.height)
                            .unwrap_or(self.size.height)
                            .min(max.unwrap_or(u16::MAX))
                            .min(self.size.height.saturating_sub(origin.y)),
                    },
                );
            }
            ViewportMode::Fixed(rect) => {
                let screen = Point::new(self.size.width, self.size.height);
                let min = self.origin.saturating_add(rect.min).component_min(screen);
                let max = self.origin.saturating_add(rect.max).component_min(screen);
                let max = max.component_max(min);

                // Both the bounds *and* the constraint come from `min`/`max`.
                // Reading them back from `self.bounds` would use the previous
                // solve's rectangle, i.e. the spacing would lag one change
                // behind the geometry it describes.
                self.bounds = Bounds::new(min, Size::new(max.x - min.x, max.y - min.y));
            }
        }
    }

    pub fn recomputed(mut self) -> Self {
        self.recompute();
        self
    }
}

impl Compare for Viewport {
    type Output = ViewportDiff;

    /// Compares the *solved* geometry, not the inputs: two viewports that solve
    /// to the same bounds and spacing produce the same frame even if they got
    /// there with a different mode or anchor.
    fn compare(&self, other: &Self) -> Self::Output {
        let mut change = ViewportDiff::empty();

        if self.mode != other.mode {
            change.insert(ViewportDiff::Mode);
        }

        if self.size() != other.size() {
            change.insert(ViewportDiff::Size);
        }

        if self.origin() != other.origin() {
            change.insert(ViewportDiff::Origin);
        }

        if self.available() != other.available() {
            change.insert(ViewportDiff::Spacing);
        }

        change
    }
}

impl Bounded<u16> for Viewport {
    fn min_x(&self) -> u16 {
        Bounded::min_x(&self.bounds)
    }
    fn min_y(&self) -> u16 {
        Bounded::min_y(&self.bounds)
    }
    fn max_x(&self) -> u16 {
        Bounded::max_x(&self.bounds)
    }
    fn max_y(&self) -> u16 {
        Bounded::max_y(&self.bounds)
    }
    fn min(&self) -> Point {
        Bounded::min(&self.bounds)
    }
    fn max(&self) -> Point {
        Bounded::max(&self.bounds)
    }
    fn width(&self) -> u16 {
        Bounded::width(&self.bounds)
    }
    fn height(&self) -> u16 {
        Bounded::height(&self.bounds)
    }
    fn area(&self) -> usize {
        Bounded::area(&self.bounds)
    }
    fn is_degenerate(&self) -> bool {
        Bounded::is_degenerate(&self.bounds)
    }
    fn rect(&self) -> Rect {
        Bounded::rect(&self.bounds)
    }
    fn bounds(&self) -> Bounds {
        Bounded::bounds(&self.bounds)
    }
    fn origin(&self) -> Point {
        Bounded::origin(&self.bounds)
    }
    fn size(&self) -> Size {
        Bounded::size(&self.bounds)
    }
}

impl From<ViewportMode> for Viewport {
    fn from(value: ViewportMode) -> Self {
        match value {
            ViewportMode::Inline(max_rows) => Viewport::Inline(max_rows),
            ViewportMode::Fullscreen => Viewport::Fullscreen(),
            ViewportMode::Fixed(rect) => Viewport::Fixed(rect),
        }
    }
}

/// How the app addresses the window.
#[derive(Debug, Copy, PartialEq, Eq, Clone, Default)]
pub enum ViewportMode {
    /// Owns the whole window.
    #[default]
    Fullscreen,
    /// An inline band with an optional maximum height.
    Inline(Option<u16>),
    /// A rectangle at the origin, in viewport-local coordinates.
    Fixed(Rect),
}

impl ViewportMode {
    pub fn is_fullscreen(&self) -> bool {
        matches!(self, ViewportMode::Fullscreen)
    }

    pub fn is_inline(&self) -> bool {
        matches!(self, ViewportMode::Inline(_))
    }

    pub fn is_fixed(&self) -> bool {
        matches!(self, ViewportMode::Fixed(_))
    }
}

utils::bitflags! {
    /// Which part of the viewport changed since the last committed frame.
    pub struct ViewportDiff: u8 {
        /// The [`ViewportMode`] changed.
        const Mode = 0;
        /// The computed viewport size changed.
        const Size = 1;
        /// The computed viewport origin changed.
        const Origin = 2;
        /// The constraints changed.
        const Spacing = 3;
    }
}
impl Default for ViewportDiff {
    fn default() -> Self {
        ViewportDiff::None
    }
}
/// Where an inline band lands once its rows are reserved.
///
/// This is the whole of the inline window arithmetic: there is no separate
/// "top" and "lines below" solver for callers to keep in sync.
///
/// The frame driver no longer reserves rows — a streaming band grows by
/// painting and scrolls at the bottom (`notes/frame-log.md`) — so this is the
/// solver for callers that do own a fixed band and must place it explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InlinePlacement {
    /// The screen row the band starts on.
    pub top: u16,
    /// Rows to append below the cursor to reserve the band.
    pub rows: u16,
    /// The *effective* offset of the cursor from the band top: the requested
    /// offset, clamped to `height - 1` so the cursor stays inside the band.
    pub offset: u16,
    /// Rows the window scrolls as a result of appending them.
    pub scrolled: u16,
}

impl InlinePlacement {
    /// Solves where a band of at most `height` rows goes for a cursor at
    /// `cursor`, with the cursor `offset` rows below the band top.
    ///
    /// `height` is capped to the screen and `offset` to `height - 1`, so the
    /// cursor always lands inside the band even when the caller's offset is
    /// stale after a resize.
    #[must_use]
    pub fn new(cursor: Point, screen: u16, offset: u16, max: u16) -> Self {
        let height = max.min(screen);
        let offset = offset.min(height.saturating_sub(1));
        let lines_below = height.saturating_sub(offset).saturating_sub(1);

        // Appending rows past the bottom scrolls the window by exactly the
        // number that did not fit.

        // Rows below the cursor's row (the cursor itself already occupies one).
        let available = screen.saturating_sub(cursor.y).saturating_sub(1);
        let scrolled = lines_below.saturating_sub(available);

        // If the cursor is already near the bottom, its row moves up by the
        // same amount the window scrolled. Clamp for a cursor reported out
        // of bounds by a confused window.
        let origin = cursor.y.saturating_sub(offset);
        let top_after_scroll = origin.saturating_sub(scrolled);
        let last_valid_top = screen.saturating_sub(height);
        let top = top_after_scroll.min(last_valid_top);

        Self {
            offset,
            top,
            rows: lines_below,
            scrolled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geometry::{Bounded as _, Outer};
    use utils::Delta;

    #[test]
    fn fullscreen_viewport_is_the_window() {
        let mut viewport = Viewport::Fullscreen().resized(Size::new(80, 24));
        assert_eq!(viewport.size(), Size::new(80, 24));
        assert_eq!(viewport.origin(), Point::ZERO);

        let before = viewport;
        viewport.fit(Size::new(10, 3));
        let after = viewport;
        assert_ne!(before, after);

        assert_eq!(viewport.size(), Size::new(80, 24));

        let before = viewport;
        viewport.resize(Size::new(100, 30));
        let after = viewport;

        assert_eq!(viewport.size(), Size::new(100, 30));
        assert_ne!(before, after);
    }

    #[test]
    fn inline_height_follows_content_between_zero_and_the_caps() {
        let mut viewport = Viewport::Inline(5).resized(Size::new(80, 24));
        viewport.fit(Size::new(20, 0));
        assert_eq!(viewport.size(), Size::new(80, 0));

        let before = viewport;
        viewport.fit(Size::new(20, 3));
        let after = viewport;
        assert_eq!(viewport.size(), Size::new(80, 3), "follows the content");
        assert_ne!(before, after);

        let before = viewport;
        viewport.fit(Size::new(20, 9));
        let after = viewport;
        assert_eq!(viewport.size(), Size::new(80, 5), "capped by the mode");
        assert_ne!(before, after);

        let before = viewport;
        viewport.resize(Size::new(80, 2));
        let after = viewport;
        assert_eq!(viewport.size(), Size::new(80, 1), "capped by the window");
        assert_ne!(before, after);
    }

    #[test]
    fn inline_height_is_capped_by_the_rows_below_the_anchor() {
        let mut viewport = Viewport::Inline(None).resized(Size::new(80, 24));
        viewport.reanchor(Point::new(0, 20));
        viewport.fit(Size::new(80, 8));

        assert_eq!(viewport.origin(), Point::new(0, 21));
        assert_eq!(viewport.size(), Size::new(80, 3), "rows 20..24 remain");
    }

    /// Before `fit`, the band is bounded by the mode, not by the window. The
    /// old solve read `self.window` and ignored `max`, which let a one-row band
    /// claim a whole screen at startup.
    #[test]
    fn an_unmeasured_inline_band_takes_the_cap_not_the_screen() {
        let viewport = Viewport::Inline(5)
            .resized(Size::new(80, 24))
            .with_origin(Point::new(0, 10));
        assert_eq!(viewport.size(), Size::new(80, 5));

        let empty = Viewport::Inline(0)
            .resized(Size::new(80, 24))
            .with_origin(Point::new(0, 10));
        assert_eq!(empty.size(), Size::new(80, 0));
    }

    #[test]
    fn budget_is_the_inline_cap_clamped_to_the_window() {
        let inline = Viewport::Inline(5).resized(Size::new(80, 24));
        assert_eq!(inline.height(), 5);

        let capped = Viewport::Inline(5).resized(Size::new(80, 3));
        assert_eq!(capped.bottom(), 3, "never more rows than the window has");

        let fullscreen = Viewport::Fullscreen().resized(Size::new(80, 24));
        assert_eq!(fullscreen.height(), 24);

        let fixed = Viewport::Fixed(Rect::new(0, 0, 20, 10)).resized(Size::new(80, 24));
        assert_eq!(fixed.height(), 10, "a fixed rect does not drive a log");
    }

    #[test]
    fn inline_band_spans_from_its_anchor() {
        let mut viewport = Viewport::Inline(5)
            .resized(Size::new(80, 24))
            .reanchored(Point::new(3, 10));
        dbg!(viewport.origin());

        viewport.fit(Size::new(20, 2));

        assert_eq!(viewport.origin(), Point::new(3, 11));
        assert_eq!(viewport.size(), Size::new(77, 2));
        assert_eq!(
            viewport.available(),
            Spacing::new(Space::Value(77), Space::Max)
        );
    }

    #[test]
    fn inline_origin_is_clamped_to_the_window() {
        let viewport = Viewport::Inline(5)
            .resized(Size::new(80, 24))
            .reanchored(Point::new(100, 30));

        assert_eq!(viewport.origin(), Point::new(80, 23));
        assert_eq!(viewport.size(), Size::new(0, 1));
    }

    #[test]
    fn fixed_rect_is_anchored_and_clipped() {
        let viewport = Viewport::Fixed(Rect::new(10, 5, 20, 10))
            .resized(Size::new(80, 24))
            .reanchored(Point::new(5, 4));
        assert_eq!(viewport.origin(), Point::new(15, 9));
        assert_eq!(viewport.size(), Size::new(20, 10));
        assert_eq!(
            viewport.available(),
            Spacing::new(Space::Value(20), Space::Value(10))
        );
    }

    #[test]
    fn fixed_rect_clips_at_the_window_edge() {
        let viewport = Viewport::Fixed(Rect::new(10, 5, 20, 10))
            .resized(Size::new(80, 24))
            .reanchored(Point::new(70, 20));

        assert_eq!(viewport.origin(), Point::new(80, 24));
        assert_eq!(viewport.size(), Size::ZERO);

        let viewport = Viewport::Fixed(Rect::new(0, 0, 20, 10))
            .resized(Size::new(80, 24))
            .reanchored(Point::new(70, 20));
        assert_eq!(viewport.origin(), Point::new(70, 20));
        assert_eq!(viewport.size(), Size::new(10, 4));
    }

    #[test]
    fn solve_is_idempotent() {
        let mut viewport = Viewport::Inline(5).resized(Size::new(80, 24));

        let before = viewport;
        viewport.fit(Size::new(20, 3));
        let after = viewport;

        // measure → fit → re-read settles in one pass; a second solve with
        // the same inputs must be a no-op or the frame loop would oscillate.
        assert_ne!(before, after);
        viewport.recompute();
        assert_eq!(
            after, viewport,
            "a second solve with the same inputs is a no-op"
        );

        let before = viewport;
        viewport.fit(Size::new(20, 3));
        let after = viewport;
        assert_eq!(before, after);
    }

    #[test]
    fn space_leaves_the_inline_axis_indefinite() {
        let fullscreen = Delta::new(Viewport::Fullscreen().resized(Size::new(80, 24)));
        assert_eq!(
            fullscreen.available(),
            Spacing::new(Space::Value(80), Space::Value(24))
        );

        let inline = Delta::new(Viewport::Inline(5).resized(Size::new(80, 24)));
        assert_eq!(
            inline.available(),
            Spacing::new(Space::Value(80), Space::Max)
        );
    }

    #[test]
    fn inline_placement_reserves_the_rows_below_the_cursor() {
        let placement = InlinePlacement::new(Point::new(0, 5), 24, 0, 3);
        assert_eq!(
            placement,
            InlinePlacement {
                top: 5,
                offset: 0,
                rows: 2,
                scrolled: 0,
            }
        );
    }

    #[test]
    fn inline_placement_scrolls_when_the_cursor_is_near_the_bottom() {
        let placement = InlinePlacement::new(Point::new(0, 23), 24, 0, 3);
        assert_eq!(
            placement,
            InlinePlacement {
                top: 21,
                offset: 0,
                rows: 2,
                scrolled: 2,
            }
        );
    }

    #[test]
    fn inline_placement_keeps_the_cursor_offset() {
        let placement = InlinePlacement::new(Point::new(0, 10), 24, 1, 3);
        assert_eq!(
            placement,
            InlinePlacement {
                top: 9,
                offset: 1,
                rows: 1,
                scrolled: 0,
            }
        );
    }

    /// A stale offset (the cursor was `9` rows into a `3`-row band, e.g. after
    /// the content shrank) is clamped, not trusted: `top` is solved from the
    /// clamped offset so the cursor still lands inside the band.
    #[test]
    fn inline_placement_clamps_a_stale_offset_into_the_band() {
        let placement = InlinePlacement::new(Point::new(0, 10), 24, 9, 3);

        assert_eq!(
            placement,
            InlinePlacement {
                top: 8,
                offset: 2,
                rows: 0,
                scrolled: 0,
            }
        );
        assert!(placement.offset < 3, "the cursor stays inside the band");
        assert!(placement.top <= 10 && 10 < placement.top + 3);
    }

    #[test]
    fn inline_placement_caps_the_band_to_the_screen() {
        let placement = InlinePlacement::new(Point::new(0, 4), 5, 0, 10);
        assert_eq!(
            placement,
            InlinePlacement {
                top: 0,
                offset: 0,
                rows: 4,
                scrolled: 4,
            }
        );
    }

    #[test]
    fn an_empty_inline_band_needs_no_rows() {
        let placement = InlinePlacement::new(Point::new(0, 4), 24, 0, 0);
        assert_eq!(
            placement,
            InlinePlacement {
                top: 4,
                offset: 0,
                rows: 0,
                scrolled: 0,
            }
        );
    }

    #[test]
    fn change_separates_inputs_from_solved_geometry() {
        let viewport = Viewport::Inline(5).resized(Size::new(80, 24));

        let mut other = viewport;
        other.fit(Size::new(20, 3));
        let diff = viewport.compare(&other);
        assert!(diff.contains(ViewportDiff::Size));
        assert!(!diff.contains(ViewportDiff::Mode));

        let mut other = viewport;
        other.resize(Size::new(100, 30));
        let change = viewport.compare(&other);
        assert!(change.contains(ViewportDiff::Size));
        assert!(change.contains(ViewportDiff::Spacing));
    }

    #[test]
    fn bounds_start_one_row_below_the_anchor() {
        fn anchor_row(cursor: u16, height: u16) -> u16 {
            cursor.saturating_add(1).min(height.saturating_sub(1))
        }
        assert_eq!(
            Viewport::Inline(24)
                .resized(Size::new(10, 24))
                .reanchored(Point::new(0, 5))
                .origin()
                .y,
            6,
            "the prompt's line stays visible"
        );
    }

    #[test]
    fn the_last_row_scrolls_the_band_into_place() {
        let viewport = Viewport::Inline(24)
            .resized(Size::new(10, 24))
            .fitted(Size::new(10, 24))
            .reanchored(Point::new(0, 23));
        // `\r\n` on the last row scrolls by one, so the band stays on the
        // new last row (23) instead of starting one below it, off-screen.
        assert_eq!(viewport.origin(), (0, 23));
    }

    #[test]
    fn a_tiny_window_clamps_to_row_zero() {
        assert_eq!(Viewport::Inline(24).fitted(Size::new(10, 0)).origin().y, 0);
        assert_eq!(Viewport::Inline(24).fitted(Size::new(10, 1)).origin().y, 0);
    }
}
