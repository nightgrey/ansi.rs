use crate::computation::TextLayout;
use geometry::{Bounded, Edges, Rect};
use utils::bitflags;

#[derive(Debug, Clone)]
pub struct LayoutComputation {
    pub(crate) cache: taffy::Cache,
    pub(crate) unrounded: taffy::Layout,
    pub(crate) finalized: taffy::Layout,
    pub(crate) dirty: Dirty,
    /// Paint-side line-layout cache: the shared text engine's output at the
    /// node's final content width. Filled by [`Document::prepare_paint`],
    /// keyed by that width (a relayout that moves the node without changing
    /// its width keeps it), cleared by `mark_dirty`/`invalidate`.
    pub(crate) text_layout: Option<(u16, TextLayout)>,
}

impl LayoutComputation {
    #[must_use]
    pub fn border(&self) -> Edges {
        Edges::new(
            self.finalized.border.left.max(0.0) as u16,
            self.finalized.border.top.max(0.0) as u16,
            self.finalized.border.right.max(0.0) as u16,
            self.finalized.border.bottom.max(0.0) as u16,
        )
    }

    #[must_use]
    pub fn padding(&self) -> Edges {
        Edges::new(
            self.finalized.padding.left.max(0.0) as u16,
            self.finalized.padding.top.max(0.0) as u16,
            self.finalized.padding.right.max(0.0) as u16,
            self.finalized.padding.bottom.max(0.0) as u16,
        )
    }

    #[must_use]
    pub fn margin(&self) -> Edges {
        Edges::new(
            self.finalized.margin.left.max(0.0) as u16,
            self.finalized.margin.top.max(0.0) as u16,
            self.finalized.margin.right.max(0.0) as u16,
            self.finalized.margin.bottom.max(0.0) as u16,
        )
    }

    /// Returns the outer bounds of the node, the "border box".
    #[must_use]
    pub fn border_bounds(&self) -> Rect {
        self.bounds()
    }

    /// Returns the inner bounds of the node, the "content box".
    #[must_use]
    pub fn content_bounds(&self) -> Rect {
        let layout = &self.finalized;

        Rect::new(
            layout.content_box_x() as u16,
            layout.content_box_y() as u16,
            layout.content_box_width() as u16,
            layout.content_box_height() as u16,
        )
    }

    pub(crate) fn mark(&mut self, dirty: Dirty) {
        self.dirty.insert(dirty);
    }

    pub(crate) fn unmark(&mut self, dirty: Dirty) {
        self.dirty.remove(dirty);
    }

    pub(crate) fn is_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    pub(crate) fn clean(&mut self) {
        self.dirty = Dirty::empty();
    }
}

impl Bounded for LayoutComputation {
    fn min_x(&self) -> u16 {
        self.finalized.location.x.max(0.0) as u16
    }

    fn min_y(&self) -> u16 {
        self.finalized.location.y.max(0.0) as u16
    }

    fn max_x(&self) -> u16 {
        (self.finalized.location.x + self.finalized.size.width).max(0.0) as u16
    }

    fn max_y(&self) -> u16 {
        (self.finalized.location.y + self.finalized.size.height).max(0.0) as u16
    }
}

impl Default for LayoutComputation {
    fn default() -> Self {
        Self {
            cache: taffy::Cache::default(),
            unrounded: taffy::Layout::default(),
            finalized: taffy::Layout::default(),
            dirty: Dirty::All,
            text_layout: None,
        }
    }
}

bitflags! {
    pub struct Dirty(u16) {
        Layout = 0,
        Measure = 1,
        Computation = 2,
    }
}
