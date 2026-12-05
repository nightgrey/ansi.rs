use crate::{Display, Element, ElementId, ElementKind, Position, Space, Spacing, LayoutStyle};
use compact_str::CompactString;
use geometry::{Bounded, Edges, Point, Rect};
use smallvec::SmallVec;
use taffy::{DetailedLayoutInfo, TraversePartialTree};
use tree::{Id, Secondary, Tree};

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
    /// Absolute (out-of-flow) children hoisted out of the normal flow so their
    /// containing block can lay them out after its in-flow children.
    pub(crate) hoisted_children: Vec<taffy::NodeId>,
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
            hoisted_children: Vec::new(),
        }
    }
}

/// Style context that holds the tree itself along with a reference to the context.
/// It implements taffy's layout traits and allows for layout computation.
#[derive(Debug)]
pub struct LayoutContext<
    'd,
    'n,
    M: MeasureFunction<'n> = fn(
        taffy::Size<Option<f32>>,
        taffy::Size<taffy::AvailableSpace>,
        ElementId,
        &Element,
    ) -> taffy::Size<f32>,
> {
    pub nodes: &'d mut Tree<ElementId, Element<'n>>,
    pub layouts: &'d mut Secondary<ElementId, Layout>,
    pub measure_function: M,
}

impl<'d, 'n, M: MeasureFunction<'n>> LayoutContext<'d, 'n, M> {
    /// A layout context over `tree`, with per-element results in `layouts`
    /// and leaf sizes answered by `measure_function`.
    #[must_use]
    pub fn new(
        tree: &'d mut Tree<ElementId, Element<'n>>,
        layouts: &'d mut Secondary<ElementId, Layout>,
        measure_function: M,
    ) -> Self {
        Self {
            nodes: tree,
            layouts,
            measure_function,
        }
    }

    /// Runs taffy's layout over `id`'s subtree given `space` of room, then
    /// rounds the results to cells.
    pub fn measure(&mut self, id: ElementId, space: Spacing) {
        let taffy_id = from_tree(id);
        taffy::compute_root_layout(
            self,
            taffy_id,
            taffy::Size {
                width: match space.width {
                    Space::Value(x) => taffy::AvailableSpace::Definite(x as f32),
                    Space::Min => taffy::AvailableSpace::MinContent,
                    Space::Max => taffy::AvailableSpace::MaxContent,
                },
                height: match space.height {
                    Space::Value(x) => taffy::AvailableSpace::Definite(x as f32),
                    Space::Min => taffy::AvailableSpace::MinContent,
                    Space::Max => taffy::AvailableSpace::MaxContent,
                },
            },
        );
        taffy::round_layout(self, taffy_id);
    }
    /// Measures `id` and hands its fresh layout to `f`.
    pub fn measure_and(
        &mut self,
        id: ElementId,
        available_space: Spacing,
        f: impl FnOnce(ElementId, &mut Layout),
    ) {
        self.measure(id, available_space);
        f(id, &mut self.layouts[id]);
    }

    /// The single compute behind both `compute_child_layout` and
    /// `compute_block_child_layout` — mirroring taffy's own `TaffyView`,
    /// where the block algorithm's per-child hook re-enters the same
    /// dispatch (with `block_ctx` threaded to the block arm only) so every
    /// child gets the algorithm its display asks for, plus caching and
    /// hidden handling.
    fn compute(
        &mut self,
        node_id: taffy::NodeId,
        inputs: taffy::LayoutInput,
        block_ctx: Option<&mut taffy::BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        if inputs.run_mode == taffy::RunMode::PerformHiddenLayout {
            return taffy::compute_hidden_layout(self, node_id);
        }

        // Absolute origins are *not* accumulated here. `compute` is re-entered
        // recursively by taffy and has no subtree-exit hook to unwind a stack
        // at, so accumulation belongs in a traversal after layout — see
        // `Document::place`.
        taffy::compute_cached_layout(self, node_id, inputs, |ctx, id, layout_input| {
            let node_key = from_taffy(id);
            let has_children = ctx.child_count(id) > 0;

            // A paragraph is an inline formatting context: its span children
            // are text runs of one leaf measurement, not boxes. They get a
            // hidden (zeroed) layout so nothing downstream sees stale bounds.
            if matches!(ctx.nodes[node_key].kind, ElementKind::Paragraph) {
                for child in ctx.child_ids(id).collect::<SmallVec<taffy::NodeId, 8>>() {
                    taffy::compute_hidden_layout(ctx, child);
                }

                return taffy::compute_leaf_layout(
                    layout_input,
                    &ctx.nodes[node_key].style,
                    |_, _| 0.0,
                    |known_dimensions, available_space| taffy::Size::<f32> {
                        width: 0.0,
                        height: 0.0,
                    },
                );
            }

            let node = &ctx.nodes[node_key];
            let style = &node.style;

            // Dispatch to a layout algorithm based on the node's display style and whether the node has children or not.
            match (style.display, has_children) {
                (Display::None, _) => taffy::compute_hidden_layout(ctx, id),
                (Display::Block, true) => {
                    taffy::compute_block_layout(ctx, id, layout_input, block_ctx)
                }
                (Display::Flex, true) => taffy::compute_flexbox_layout(ctx, id, layout_input),
                (_, false) | (Display::Inline, _) => taffy::compute_leaf_layout(
                    layout_input,
                    style,
                    |_, _| 0.0,
                    |known_dimensions, available_space| {
                        (ctx.measure_function)(known_dimensions, available_space, node_key, node)
                    },
                ),
            }
        })
    }

    /// Prints taffy's tree of `root` for debugging.
    pub(crate) fn print_tree(&mut self, root: ElementId) {
        taffy::util::print_tree(self, from_tree(root));
    }

    fn style(&self, id: taffy::NodeId) -> &LayoutStyle {
        &self.node(id).style
    }

    #[inline]
    fn node(&self, node_id: taffy::NodeId) -> &tree::Node<ElementId, Element<'n>> {
        self.nodes
            .node(from_taffy(node_id))
            .expect("node must exist")
    }

    #[inline]
    fn node_mut(&mut self, node_id: taffy::NodeId) -> &mut tree::Node<ElementId, Element<'n>> {
        self.nodes
            .node_mut(from_taffy(node_id))
            .expect("node must exist")
    }

    #[inline]
    fn layout(&self, node_id: taffy::NodeId) -> &Layout {
        &self.layouts[from_taffy(node_id)]
    }

    #[inline]
    fn layout_mut(&mut self, node_id: taffy::NodeId) -> &mut Layout {
        &mut self.layouts[from_taffy(node_id)]
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::TraversePartialTree for LayoutContext<'_, 'n, M> {
    type ChildIter<'a>
        = LayoutChildren<'a>
    where
        Self: 'a;

    fn child_ids(&self, parent_node_id: taffy::NodeId) -> Self::ChildIter<'_> {
        LayoutChildren(self.nodes.children(from_taffy(parent_node_id)))
    }

    fn child_count(&self, parent_node_id: taffy::NodeId) -> usize {
        self.nodes.children(from_taffy(parent_node_id)).count()
    }

    fn get_child_id(&self, parent_node_id: taffy::NodeId, child_index: usize) -> taffy::NodeId {
        from_tree(
            self.nodes
                .children(from_taffy(parent_node_id))
                .nth(child_index)
                .unwrap(),
        )
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::TraverseTree for LayoutContext<'_, 'n, M> {}

impl<'n, M: MeasureFunction<'n>> taffy::LayoutPartialTree for LayoutContext<'_, 'n, M> {
    type CoreContainerStyle<'a>
        = &'a LayoutStyle
    where
        Self: 'a;
    type CustomIdent = CompactString;

    #[inline(always)]
    fn get_core_container_style(&self, node_id: taffy::NodeId) -> Self::CoreContainerStyle<'_> {
        self.style(node_id)
    }

    #[inline(always)]
    fn resolve_calc_value(&self, _val: *const (), _basis: f32) -> f32 {
        0.0
    }

    #[inline(always)]
    fn set_unrounded_layout(&mut self, node_id: taffy::NodeId, layout: &taffy::Layout) {
        self.layout_mut(node_id).unrounded = *layout;
    }

    fn compute_child_layout(
        &mut self,
        node_id: taffy::NodeId,
        inputs: taffy::LayoutInput,
    ) -> taffy::LayoutOutput {
        self.compute(node_id, inputs, None)
    }
}

impl<'n, M: MeasureFunction<'n>> LayoutContext<'_, 'n, M> {}

impl<'n, M: MeasureFunction<'n>> taffy::CacheTree for LayoutContext<'_, 'n, M> {
    fn cache_get(
        &mut self,
        node_id: taffy::NodeId,
        input: &taffy::LayoutInput,
    ) -> Option<taffy::LayoutOutput> {
        self.layout_mut(node_id).cache.get(input)
    }

    fn cache_store(
        &mut self,
        node_id: taffy::NodeId,
        input: &taffy::LayoutInput,
        layout_output: taffy::LayoutOutput,
    ) {
        self.layout_mut(node_id).cache.store(input, layout_output);
    }

    fn cache_clear(&mut self, node_id: taffy::NodeId) {
        self.layout_mut(node_id).cache.clear();
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::LayoutFlexboxContainer for LayoutContext<'_, 'n, M> {
    type FlexboxContainerStyle<'a>
        = &'a LayoutStyle
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a LayoutStyle
    where
        Self: 'a;

    fn get_flexbox_container_style(
        &self,
        node_id: taffy::NodeId,
    ) -> Self::FlexboxContainerStyle<'_> {
        self.style(node_id)
    }

    fn get_flexbox_child_style(&self, child_node_id: taffy::NodeId) -> Self::FlexboxItemStyle<'_> {
        self.style(child_node_id)
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::LayoutBlockContainer for LayoutContext<'_, 'n, M> {
    type BlockContainerStyle<'a>
        = &'a LayoutStyle
    where
        Self: 'a;
    type BlockItemStyle<'a>
        = &'a LayoutStyle
    where
        Self: 'a;

    fn get_block_container_style(&self, node_id: taffy::NodeId) -> Self::BlockContainerStyle<'_> {
        self.style(node_id)
    }

    fn get_block_child_style(&self, child_node_id: taffy::NodeId) -> Self::BlockItemStyle<'_> {
        self.style(child_node_id)
    }

    fn compute_block_child_layout(
        &mut self,
        node_id: taffy::NodeId,
        inputs: taffy::LayoutInput,
        block_ctx: Option<&mut taffy::BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        // NOT `compute_block_layout` directly: that would force the block
        // algorithm onto every child of a block container regardless of its
        // display (flex containers, paragraphs, leaves), skipping the cache
        // and the hidden pass along the way.
        self.compute(node_id, inputs, block_ctx)
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::RoundTree for LayoutContext<'_, 'n, M> {
    fn get_unrounded_layout(&self, node_id: taffy::NodeId) -> taffy::Layout {
        self.layout(node_id).unrounded
    }

    fn set_final_layout(&mut self, node_id: taffy::NodeId, layout: &taffy::Layout) {
        self.layout_mut(node_id).finalized = *layout;
    }

    #[inline(always)]
    fn is_out_of_flow(&self, node_id: taffy::NodeId) -> bool {
        let node = self.node(node_id);
        node.style.position == Position::Absolute && node.style.display != Display::None
    }

    #[inline(always)]
    fn hoisted_child_count(&self, node_id: taffy::NodeId) -> usize {
        let hoisted = &self.layout(node_id).hoisted_children;
        if !hoisted.is_empty() {
            hoisted.len()
        } else {
            self.nodes.children(from_taffy(node_id)).count()
        }
    }

    #[inline(always)]
    fn get_hoisted_child_id(&self, node_id: taffy::NodeId, index: usize) -> taffy::NodeId {
        let hoisted = &self.layout(node_id).hoisted_children;
        if !hoisted.is_empty() {
            hoisted[index]
        } else {
            self.nodes
                .children(from_taffy(node_id))
                .nth(index)
                .map(from_tree)
                .unwrap()
        }
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::LayoutContainingBlock for LayoutContext<'_, 'n, M> {
    type OofItemStyle<'a>
        = &'a LayoutStyle
    where
        Self: 'a;

    #[inline(always)]
    fn get_oof_item_style(&self, node_id: taffy::NodeId) -> Self::OofItemStyle<'_> {
        self.style(node_id)
    }

    #[inline(always)]
    fn clear_hoisted_children(&mut self, node_id: taffy::NodeId) {
        self.layout_mut(node_id).hoisted_children.clear();
    }

    #[inline(always)]
    fn add_hoisted_children(&mut self, node_id: taffy::NodeId, hoisted: &[taffy::NodeId]) {
        self.layout_mut(node_id)
            .hoisted_children
            .extend_from_slice(hoisted);
    }

    #[inline(always)]
    fn get_detailed_layout_info(
        &self,
        node_id: taffy::NodeId,
    ) -> &DetailedLayoutInfo<Self::CustomIdent> {
        &DetailedLayoutInfo::None
        // &self.taffy.nodes[node_id.into()].detailed_layout_info
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::PrintTree for LayoutContext<'_, 'n, M> {
    fn get_debug_label(&self, node_id: taffy::NodeId) -> &'static str {
        let style = self.style(node_id);

        match style.display {
            Display::Inline => match &self.node(node_id).kind {
                ElementKind::Span(_) => "Span (Inline)",
                ElementKind::Paragraph => "Paragraph (Inline)",
                ElementKind::Div => "Div (Inline)",
            },
            Display::Block => match &self.node(node_id).kind {
                ElementKind::Span(_) => "Span (Block)",
                ElementKind::Paragraph => "Paragraph (Block)",
                ElementKind::Div => "Div (Block)",
            },
            Display::Flex => match &self.node(node_id).kind {
                ElementKind::Span(_) => "Span (Flex)",
                ElementKind::Paragraph => "Paragraph (Flex)",
                ElementKind::Div => "Div (Flex)",
            },
            Display::None => match &self.node(node_id).kind {
                ElementKind::Span(_) => "Span (None)",
                ElementKind::Paragraph => "Paragraph (None)",
                ElementKind::Div => "Div (None)",
            },
        }
    }

    fn get_final_layout(&self, node_id: taffy::NodeId) -> taffy::Layout {
        self.layout(node_id).finalized
    }
}

/// Iterates over the children of a node, returning the [`taffy::NodeId`] of each.
pub struct LayoutChildren<'a>(tree::iter::Children<'a, ElementId, Element<'a>>);

impl Iterator for LayoutChildren<'_> {
    type Item = taffy::NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(from_tree)
    }
}

/// Measures the intrinsic size of a leaf (inline / no-children) node.
///
/// Blanket-implemented for any `FnMut` with the matching signature — this trait
/// exists solely to collapse an otherwise 7-fold-repeated where-clause on
/// [`LayoutContext`] and its taffy trait impls.
pub trait MeasureFunction<'n>:
    FnMut(
    taffy::Size<Option<f32>>,
    taffy::Size<taffy::AvailableSpace>,
    ElementId,
    &Element<'n>,
) -> taffy::Size<f32>
{
}

impl<'n, F> MeasureFunction<'n> for F where
    F: FnMut(
        taffy::Size<Option<f32>>,
        taffy::Size<taffy::AvailableSpace>,
        ElementId,
        &Element<'n>,
    ) -> taffy::Size<f32>
{
}

/// Convert a tree-crate id to a taffy node id.
#[inline]
pub fn from_tree<K: Id>(id: K) -> taffy::NodeId {
    taffy::NodeId::new(id.data().as_ffi())
}

/// Convert a taffy node id to a tree-crate id.
#[inline]
pub fn from_taffy<K: Id>(id: taffy::NodeId) -> K {
    slotmap::KeyData::from_ffi(u64::from(id)).into()
}
