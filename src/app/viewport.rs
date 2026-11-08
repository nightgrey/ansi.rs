//! The solved frame geometry.
//!
//! A [`ViewportState`] is the one description of *where the frame goes*, shared by
//! every stage: the content is measured against [`ViewportState::spacing`], painted
//! into a buffer of [`ViewportState::size`], and addressed at
//! [`ViewportState::origin`].
//!
//! ```text
//! inputs                     solve                 outputs
//! ───────────────────────    ──────────────────    ─────────────────────────
//! ViewportMode               Viewport::solve       bounds   (screen coords)
//! window: Size          ───►                       spacing  (measure constraint)
//! content: Option<Size>                            │
//! anchor: Point                                    ▼
//!                                            Viewport::compute
//! ```
//!
//! Every setter writes one input and re-solves; the solve is a handful of
//! saturating `u16` operations, so there is no dirty flag to forget.
//!
//! # Modes
//!
//! | Mode | Owns | Height |
//! |---|---|---|
//! | [`ViewportMode::Fullscreen`] | the whole window | the window |
//! | [`ViewportMode::Inline`] | a band at the anchor, on the main screen | shrink-wraps to the content, capped |
//! | [`ViewportMode::Fixed`] | a rectangle at the anchor | the rectangle, clipped |
//!
//! [`ViewportMode`] is branched on in exactly two places, both named: the solve
//! below and the encoder's addressing. Nothing else inspects the mode.

use crate::{Space, Spacing};
use geometry::{Bounded, Bounds, OrdBy, Point, Rect, Size};
use number::{SaturatingAdd, Zero};
use utils::Compare;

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewportStateInput {
    /// The measured window size.
    size: Size,
    /// The requested top-left anchor.
    origin: Point,
    /// The measured content size.
    content: Option<Size>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewportStateOutput {
    /// Computed viewport bounds, in screen coordinates.
    bounds: Bounds,
    /// Computed constraint content is measured under.
    spacing: Spacing,
}

impl ViewportStateOutput {
    pub fn spacing(&self) -> Spacing {
        self.spacing
    }
}
impl Bounded<u16> for ViewportStateOutput {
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

/// Viewport geometry
///
/// ```
/// use geometry::{Bounded, Point, Size};
/// use kosmos::{ViewportState, ViewportMode};
///
/// // An 80x24 window, an inline band capped at 5 rows at row 10.
/// let mut viewport = ViewportState::inline(Size::new(80, 24), 5, Point::new(0, 10));
///
/// // Before the content is measured the band takes the maximum height.
/// assert_eq!(viewport.size(), Size::new(80, 5));
///
/// viewport.fit(Size::new(80, 3));
/// assert_eq!(viewport.size(), Size::new(80, 3));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewportState {
    /// How the viewport addresses the window.
    mode: ViewportMode,
    /// Current state and measurements
    input: ViewportStateInput,
    /// Computed outputs
    output: ViewportStateOutput,
}

impl ViewportState {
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

    pub fn state(&self) -> &ViewportStateInput {
        &self.input
    }

    pub fn computation(&self) -> &ViewportStateOutput {
        &self.output
    }

    pub fn spacing(&self) -> Spacing {
        self.output.spacing
    }

    pub fn content(&self) -> Option<Size> {
        self.input.content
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

    pub fn with_mode(mut self, mode: ViewportMode) -> Self {
        self.set_mode(mode);
        self
    }

    pub fn set_mode(&mut self, mode: ViewportMode) -> &mut Self {
        if self.mode != mode {
            self.mode = mode;
            self.compute();
        }
        self
    }

    pub fn with_size(mut self, window: Size) -> Self {
        self.set_size(window);
        self
    }

    pub fn set_size(&mut self, window: Size) -> &mut Self {
        if self.input.size != window {
            self.input.size = window;
            self.compute();
        }
        self
    }

    pub fn with_origin(mut self, origin: Point) -> Self {
        self.set_origin(origin);
        self
    }

    pub fn set_origin(&mut self, origin: Point) -> &mut Self {
        if self.input.origin != origin {
            self.input.origin = origin;
            self.compute();
        }
        self
    }

    pub fn with_content(mut self, content: impl Into<Option<Size>>) -> Self {
        self.set_content(content);
        self
    }

    pub fn set_content(&mut self, content: impl Into<Option<Size>>) -> &mut Self {
        let content: Option<Size> = content.into();
        if self.input.content != content {
            self.input.content = content;
            self.compute();
        }
        self
    }

    pub fn with_max_height(mut self, height: impl Into<Option<u16>>) -> Self {
        self.set_max_height(height);
        self
    }

    pub fn set_max_height(&mut self, height: impl Into<Option<u16>>) -> &mut Self {
        match self.mode {
            ViewportMode::Inline(previous) => {
                let height = height.into();
                if previous != height {
                    self.mode = ViewportMode::Inline(height);
                    self.compute();
                }
            }
            _ => {}
        }
        self
    }

    pub fn with_rect(mut self, area: Rect) -> Self {
        self.set_rect(area);
        self
    }

    pub fn set_rect(&mut self, area: Rect) -> &mut Self {
        match self.mode {
            ViewportMode::Fixed(previous) => {
                if previous != area {
                    self.mode = ViewportMode::Fixed(area);
                    self.compute();
                }
            }
            _ => {}
        }
        self
    }

    /// Switches the mode and re-solves.
    pub fn switch(&mut self, mode: ViewportMode) {
        self.switch_and_then(mode, || {});
    }

    pub fn switch_and_then(&mut self, mode: ViewportMode, f: impl FnOnce()) {
        if self.mode != mode {
            self.set_mode(mode);
            self.compute();
            f()
        }
    }
    /// Updates the window size and re-solves.
    pub fn resize(&mut self, size: impl Bounded) {
        self.resize_and_then(size, || {})
    }

    /// Switches the mode and re-solves.
    pub fn resize_and_then(&mut self, size: impl Bounded, f: impl FnOnce()) {
        let size = size.size();
        if self.input.size != size {
            self.set_size(size);
            self.compute();
            f();
        }
    }

    /// Records the size the content measured and re-solves.
    pub fn fit(&mut self, content: impl Into<Option<Size>>) {
        let content = content.into();
        if self.input.content != content {
            self.set_content(content);
            self.compute();
        }
    }

    /// Moves the requested top-left corner and re-solves.
    pub fn reanchor(&mut self, anchor: Point) {
        if self.input.origin != anchor {
            self.set_origin(anchor);
            self.compute();
        }
    }

    /// Moves the requested top-left corner and re-solves.
    pub fn reanchor_and_then(&mut self, anchor: Point, f: impl FnOnce()) {
        if self.input.origin != anchor {
            self.set_origin(anchor);
            self.compute();
            f()
        }
    }

    /// Recomputes `bounds` and `spacing` from the inputs.
    fn compute(&mut self) {
        let state = self.state();
        let bounds = self.computation();
        (self.output.bounds, self.output.spacing) = match self.mode {
            ViewportMode::Fullscreen => (
                Bounds::new(Point::ZERO, state.size),
                Spacing::new(
                    Space::Value(state.size.width),
                    Space::Value(state.size.height),
                ),
            ),
            ViewportMode::Inline(max) => {
                let anchor = Point::new(
                    self.input.origin.x,
                    state
                        .origin
                        .y
                        .saturating_add(1)
                        .min(state.size.height().saturating_sub(1)),
                )
                .component_min(Point::new(state.size.width, state.size.height));

                let size = Size {
                    width: state.size.width.saturating_sub(anchor.x),
                    height: state
                        .content
                        .map(|c| c.height)
                        .unwrap_or_else(|| state.size.height)
                        .min(max.unwrap_or(u16::MAX))
                        .min(state.size.height.saturating_sub(anchor.y)),
                };

                (
                    Bounds::new(anchor, size),
                    // Measuring is how the band learns its height, so the vertical
                    // axis stays indefinite here even though painting is capped.
                    Spacing::new(Space::Value(size.width), Space::Max),
                )
            }
            ViewportMode::Fixed(rect) => {
                let content = state.content.unwrap_or_else(|| state.size);
                let screen = Point::new(state.size.width, state.size.height);
                let min = state.origin.saturating_add(rect.min).component_min(screen);
                let max = state.origin.saturating_add(rect.max).component_min(screen);
                let max = max.component_max(min);

                // Both the bounds *and* the constraint come from `min`/`max`.
                // Reading them back from `self.bounds` would use the previous
                // solve's rectangle, i.e. the spacing would lag one change
                // behind the geometry it describes.
                let size = Size::new(max.x - min.x, max.y - min.y);

                (
                    Bounds::new(min, size),
                    Spacing::new(Space::Value(size.width), Space::Value(size.height)),
                )
            }
        }
    }

    fn computed(mut self) -> Self {
        self.compute();
        self
    }
}

impl Compare for ViewportState {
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

        if self.spacing() != other.spacing() {
            change.insert(ViewportDiff::Spacing);
        }

        change
    }
}
impl Bounded<u16> for ViewportState {
    fn min_x(&self) -> u16 {
        Bounded::min_x(&self.output)
    }
    fn min_y(&self) -> u16 {
        Bounded::min_y(&self.output)
    }
    fn max_x(&self) -> u16 {
        Bounded::max_x(&self.output)
    }
    fn max_y(&self) -> u16 {
        Bounded::max_y(&self.output)
    }
    fn min(&self) -> Point {
        Bounded::min(&self.output)
    }
    fn max(&self) -> Point {
        Bounded::max(&self.output)
    }
    fn width(&self) -> u16 {
        Bounded::width(&self.output)
    }
    fn height(&self) -> u16 {
        Bounded::height(&self.output)
    }
    fn area(&self) -> usize {
        Bounded::area(&self.output)
    }
    fn is_degenerate(&self) -> bool {
        Bounded::is_degenerate(&self.output)
    }
    fn rect(&self) -> Rect {
        Bounded::rect(&self.output)
    }
    fn bounds(&self) -> Bounds {
        Bounded::bounds(&self.output)
    }
    fn origin(&self) -> Point {
        Bounded::origin(&self.output)
    }
    fn size(&self) -> Size {
        Bounded::size(&self.output)
    }
}
impl From<ViewportMode> for ViewportState {
    fn from(value: ViewportMode) -> Self {
        match value {
            ViewportMode::Inline(max_rows) => ViewportState::Inline(max_rows),
            ViewportMode::Fullscreen => ViewportState::Fullscreen(),
            ViewportMode::Fixed(rect) => ViewportState::Fixed(rect),
        }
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
        let mut viewport = ViewportState::Fullscreen().with_size(Size::new(80, 24));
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
        let mut viewport = ViewportState::Inline(5).with_size(Size::new(80, 24));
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
        let mut viewport = ViewportState::Inline(None).with_size(Size::new(80, 24));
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
        let viewport = ViewportState::Inline(5)
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(0, 10));
        assert_eq!(viewport.size(), Size::new(80, 5));

        let empty = ViewportState::Inline(0)
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(0, 10));
        assert_eq!(empty.size(), Size::new(80, 0));
    }

    #[test]
    fn budget_is_the_inline_cap_clamped_to_the_window() {
        let inline = ViewportState::Inline(5).with_size(Size::new(80, 24));
        assert_eq!(inline.height(), 5);

        let capped = ViewportState::Inline(5).with_size(Size::new(80, 3));
        assert_eq!(capped.bottom(), 3, "never more rows than the window has");

        let fullscreen = ViewportState::Fullscreen().with_size(Size::new(80, 24));
        assert_eq!(fullscreen.height(), 24);

        let fixed = ViewportState::Fixed(Rect::new(0, 0, 20, 10)).with_size(Size::new(80, 24));
        assert_eq!(fixed.height(), 10, "a fixed rect does not drive a log");
    }

    #[test]
    fn inline_band_spans_from_its_anchor() {
        let mut viewport = ViewportState::Inline(5)
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(3, 10));
        dbg!(viewport.origin());

        viewport.fit(Size::new(20, 2));

        assert_eq!(viewport.origin(), Point::new(3, 11));
        assert_eq!(viewport.size(), Size::new(77, 2));
        assert_eq!(
            viewport.spacing(),
            Spacing::new(Space::Value(77), Space::Max)
        );
    }

    #[test]
    fn inline_origin_is_clamped_to_the_window() {
        let viewport = ViewportState::Inline(5)
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(100, 30));

        assert_eq!(viewport.origin(), Point::new(80, 23));
        assert_eq!(viewport.size(), Size::new(0, 1));
    }

    #[test]
    fn fixed_rect_is_anchored_and_clipped() {
        let viewport = ViewportState::Fixed(Rect::new(10, 5, 20, 10))
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(5, 4));
        assert_eq!(viewport.origin(), Point::new(15, 9));
        assert_eq!(viewport.size(), Size::new(20, 10));
        assert_eq!(
            viewport.spacing(),
            Spacing::new(Space::Value(20), Space::Value(10))
        );
    }

    #[test]
    fn fixed_rect_clips_at_the_window_edge() {
        let viewport = ViewportState::Fixed(Rect::new(10, 5, 20, 10))
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(70, 20));

        assert_eq!(viewport.origin(), Point::new(80, 24));
        assert_eq!(viewport.size(), Size::ZERO);

        let viewport = ViewportState::Fixed(Rect::new(0, 0, 20, 10))
            .with_size(Size::new(80, 24))
            .with_origin(Point::new(70, 20));
        assert_eq!(viewport.origin(), Point::new(70, 20));
        assert_eq!(viewport.size(), Size::new(10, 4));
    }

    #[test]
    fn solve_is_idempotent() {
        let mut viewport = ViewportState::Inline(5).with_size(Size::new(80, 24));

        let before = viewport;
        viewport.fit(Size::new(20, 3));
        let after = viewport;

        // measure → fit → re-read settles in one pass; a second solve with
        // the same inputs must be a no-op or the frame loop would oscillate.
        assert_ne!(before, after);
        viewport.compute();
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
        let fullscreen = Delta::new(ViewportState::Fullscreen().with_size(Size::new(80, 24)));
        assert_eq!(
            fullscreen.spacing(),
            Spacing::new(Space::Value(80), Space::Value(24))
        );

        let inline = Delta::new(ViewportState::Inline(5).with_size(Size::new(80, 24)));
        assert_eq!(inline.spacing(), Spacing::new(Space::Value(80), Space::Max));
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
    fn change_reports_spacing_independently_of_bounds() {
        // Spacing used to be checked only when `bounds` differed, so a
        // constraint change with the same rectangle was invisible.
        let viewport = ViewportState::Fullscreen().with_size(Size::new(80, 24));
        let mut other = viewport;
        other.output.spacing = Spacing::new(Space::Value(80), Space::Max);

        assert_eq!(
            viewport.compare(&other),
            ViewportDiff::Spacing,
            "same bounds, different measurement constraint"
        );
    }

    #[test]
    fn change_separates_inputs_from_solved_geometry() {
        let viewport = ViewportState::Inline(5).with_size(Size::new(80, 24));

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
            ViewportState::Inline(24)
                .with_size(Size::new(10, 24))
                .with_origin(Point::new(0, 5))
                .origin()
                .y,
            6,
            "the prompt's line stays visible"
        );
    }

    #[test]
    fn the_last_row_scrolls_the_band_into_place() {
        let viewport = ViewportState::Inline(24)
            .with_content(Size::new(10, 24))
            .with_origin(Point::new(0, 23));
        // `\r\n` on the last row scrolls by one, so the band starts on the
        // new last row instead of off-screen.
        assert_eq!(viewport.origin(), (23, 24));
    }

    #[test]
    fn a_tiny_window_clamps_to_row_zero() {
        assert_eq!(
            ViewportState::Inline(24)
                .with_content(Size::new(10, 0))
                .origin()
                .y,
            0
        );
        assert_eq!(
            ViewportState::Inline(24)
                .with_content(Size::new(10, 1))
                .origin()
                .y,
            0
        );
    }
}
