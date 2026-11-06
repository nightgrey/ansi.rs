use geometry::{Bounded, Edges, Point, Rect};
use tree::Id;

/// The resolved geometry of one element: taffy's layout, in parent-relative
/// and absolute frames, plus the taffy cache the next measure reuses.
#[derive(Debug, Clone)]
pub struct Layout {
    pub(crate) cache: taffy::Cache,
    pub(crate) unrounded: taffy::Layout,
    pub(crate) finalized: taffy::Layout,
    /// The border box's top-left corner in **absolute** (viewport) cells.
    ///
    /// taffy reports a location relative to the parent, which is the right
    /// frame for the layout algorithms and the wrong one for everybody else —
    /// hit-testing, layer clips and input routing all have to answer "where on
    /// screen is this?". `Document::place` accumulates it down the tree once
    /// per layout pass so nothing downstream re-walks to find out.
    pub(crate) origin: Point,
}

impl Layout {
    /// The resolved border widths, in cells.
    #[must_use]
    pub fn border(&self) -> Edges {
        Edges::new(
            self.finalized.border.left.max(0.0) as u16,
            self.finalized.border.top.max(0.0) as u16,
            self.finalized.border.right.max(0.0) as u16,
            self.finalized.border.bottom.max(0.0) as u16,
        )
    }

    /// The resolved padding widths, in cells.
    #[must_use]
    pub fn padding(&self) -> Edges {
        Edges::new(
            self.finalized.padding.left.max(0.0) as u16,
            self.finalized.padding.top.max(0.0) as u16,
            self.finalized.padding.right.max(0.0) as u16,
            self.finalized.padding.bottom.max(0.0) as u16,
        )
    }

    /// The resolved margin widths, in cells.
    #[must_use]
    pub fn margin(&self) -> Edges {
        Edges::new(
            self.finalized.margin.left.max(0.0) as u16,
            self.finalized.margin.top.max(0.0) as u16,
            self.finalized.margin.right.max(0.0) as u16,
            self.finalized.margin.bottom.max(0.0) as u16,
        )
    }

    /// The node's own top-left corner *within its parent's border box* —
    /// taffy's frame of reference, and the one the recursive paint walk
    /// translates by. Everyone else wants [`origin`](Self::origin).
    #[must_use]
    pub fn local_origin(&self) -> Point {
        Point::new(
            self.finalized.location.x.max(0.0) as u16,
            self.finalized.location.y.max(0.0) as u16,
        )
    }

    /// Returns the outer bounds of the node, the "border box", in **absolute**
    /// coordinates.
    #[must_use]
    pub fn border_bounds(&self) -> Rect {
        self.border_box(self.origin)
    }

    /// Returns the inner bounds of the node, the "content box", in
    /// **absolute** coordinates.
    #[must_use]
    pub fn content_bounds(&self) -> Rect {
        self.content_box(self.origin)
    }

    /// [`border_bounds`](Self::border_bounds) relative to the parent's border
    /// box.
    #[must_use]
    pub fn local_border_bounds(&self) -> Rect {
        self.border_box(self.local_origin())
    }

    /// [`content_bounds`](Self::content_bounds) relative to the parent's
    /// border box.
    #[must_use]
    pub fn local_content_bounds(&self) -> Rect {
        self.content_box(self.local_origin())
    }

    /// Both frames of reference differ only in where the box starts, so both
    /// are one function of an origin — the absolute and local forms cannot
    /// drift apart into disagreeing about a size or an edge.
    fn border_box(&self, origin: Point) -> Rect {
        Rect::new(
            origin.x,
            origin.y,
            self.finalized.size.width.max(0.0) as u16,
            self.finalized.size.height.max(0.0) as u16,
        )
    }

    fn content_box(&self, origin: Point) -> Rect {
        // taffy's own definition: the content box starts one border plus one
        // padding in from the border box. Spelled with the rounded `u16`
        // edges rather than `content_box_x()` so it lands on the same cell the
        // border and padding were drawn at.
        let (border, padding) = (self.border(), self.padding());

        Rect::new(
            origin.x + border.left + padding.left,
            origin.y + border.top + padding.top,
            self.finalized.content_box_width().max(0.0) as u16,
            self.finalized.content_box_height().max(0.0) as u16,
        )
    }

    pub(crate) fn invalidate(&mut self) {
        self.cache.clear();
    }
}

/// **Absolute**, deliberately: this is the trait generic geometry code reaches
/// for, and a `contains(point)` or an `intersect(clip)` against a
/// parent-relative box is silently wrong for every node but the root. The
/// relative frame is available, but only under a name that says so
/// ([`Layout::local_border_bounds`]).
impl Bounded<u16> for Layout {
    fn min_x(&self) -> u16 {
        self.origin.x
    }

    fn min_y(&self) -> u16 {
        self.origin.y
    }

    fn max_x(&self) -> u16 {
        self.origin.x + self.finalized.size.width.max(0.0) as u16
    }

    fn max_y(&self) -> u16 {
        self.origin.y + self.finalized.size.height.max(0.0) as u16
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            cache: taffy::Cache::default(),
            unrounded: taffy::Layout::default(),
            finalized: taffy::Layout::default(),
            origin: Point::ZERO,
        }
    }
}
