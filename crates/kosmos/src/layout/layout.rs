use compact_str::CompactString;
use slotmap::Key;
use taffy::{BlockContext, LayoutInput, LayoutOutput};
use crate::layout::TextLayout;
use geometry::{Bounded, Edges, Rect, Size};
use tree::{Id, Secondary, Tree};
use utils::bitflags;
use crate::{Display, Element, ElementId, ElementKind, Sizing, Space, Style};
use super::measure_block;


#[derive(Debug, Clone)]
pub struct Layout {
    pub(crate) cache: taffy::Cache,
    pub(crate) unrounded: taffy::Layout,
    pub(crate) finalized: taffy::Layout,
    pub(crate) dirty: Dirty,
    /// Paint-side line-layout cache: the shared text engine's output at the
    /// node's final content width. Filled by [`Document::prepare_paint`],
    /// keyed by that width (a relayout that moves the node without changing
    /// its width keeps it), cleared by `mark_dirty`/`invalidate`.
    pub(crate) text: Option<(u16, TextLayout)>,
}

impl Layout {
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
        self.rect()
    }

    /// Returns the inner bounds of the node, the "content box".
    #[must_use]
    pub fn content_bounds(&self) -> Rect {
        let layout = &self.finalized;

        Rect::bounds(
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

impl Bounded<u16> for Layout {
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

impl Default for Layout {
    fn default() -> Self {
        Self {
            cache: taffy::Cache::default(),
            unrounded: taffy::Layout::default(),
            finalized: taffy::Layout::default(),
            dirty: Dirty::All,
            text: None,
        }
    }
}

bitflags! {
    pub struct Dirty(u16) {
        Style = 0,
        Measure = 1,
        Computation = 2,
    }
}



/// Style context that holds the tree itself along with a reference to the context.
/// It implements taffy's layout traits and allows for layout computation.
#[derive(Debug)]
pub struct LayoutContext<'d, 'n, M: MeasureFunction<'n> = fn(taffy::Size<Option<f32>>, taffy::Size<taffy::AvailableSpace>, ElementId, &Element) -> taffy::Size<f32>> {
    pub tree: &'d mut Tree<ElementId, Element<'n>>,
    pub layouts: &'d mut Secondary<ElementId, Layout>,
    pub measure_function: M,
}

impl<'d, 'n, M: MeasureFunction<'n>> LayoutContext<'d, 'n, M> {
    pub fn new(
        tree: &'d mut Tree<ElementId, Element<'n>>,
        layouts: &'d mut Secondary<ElementId, Layout>,
        measure_function: M,
    ) -> Self {
        Self {
            tree,
            layouts,
            measure_function,
        }
    }

    pub fn compute_layout(&mut self, id: ElementId, available_space: Sizing<Space>) {
        let taffy_id = from_tree(id);
        taffy::compute_root_layout(self, taffy_id, taffy::Size { width: available_space.width.into(), height: available_space.height.into() });
        taffy::round_layout(self, taffy_id);
    }

    pub(crate) fn print_tree(&mut self, root: ElementId) {
        taffy::util::print_tree(self, from_tree(root));
    }

    fn style(&self, id: taffy::NodeId) -> &Style {
        &self.node(id).style
    }

    #[inline]
    fn node(&self, node_id: taffy::NodeId) -> &tree::Node<ElementId, Element<'n>> {
        self.tree
            .get_node(from_taffy(node_id))
            .expect("node must exist")
    }

    #[inline]
    fn node_mut(&mut self, node_id: taffy::NodeId) -> &mut tree::Node<ElementId, Element<'n>> {
        self.tree
            .get_node_mut(from_taffy(node_id))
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
        LayoutChildren(self.tree.children(from_taffy(parent_node_id)))
    }

    fn child_count(&self, parent_node_id: taffy::NodeId) -> usize {
        self.tree.children(from_taffy(parent_node_id)).count()
    }

    fn get_child_id(&self, parent_node_id: taffy::NodeId, child_index: usize) -> taffy::NodeId {
        from_tree(
            self.tree
                .children(from_taffy(parent_node_id))
                .nth(child_index)
                .unwrap(),
        )
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::TraverseTree for LayoutContext<'_, 'n, M> {}

impl<'n, M: MeasureFunction<'n>> taffy::LayoutPartialTree for LayoutContext<'_, 'n, M> {
    type CoreContainerStyle<'a>
    = &'a Style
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
        self.dispatch_layout(node_id, inputs, None)
    }
}

impl<'n, M: MeasureFunction<'n>> LayoutContext<'_, 'n, M> {
    /// The single display dispatch behind both `compute_child_layout` and
    /// `compute_block_child_layout` — mirroring taffy's own `TaffyView`,
    /// where the block algorithm's per-child hook re-enters the same
    /// dispatch (with `block_ctx` threaded to the block arm only) so every
    /// child gets the algorithm its display asks for, plus caching and
    /// hidden handling.
    fn dispatch_layout(
        &mut self,
        node_id: taffy::NodeId,
        inputs: taffy::LayoutInput,
        block_ctx: Option<&mut BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        if inputs.run_mode == taffy::RunMode::PerformHiddenLayout {
            return taffy::compute_hidden_layout(self, node_id);
        }

        taffy::compute_cached_layout(self, node_id, inputs, |ctx, node_id, inputs| {
            measure_block(block_ctx, ctx, node_id, inputs)
        })
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::CacheTree for LayoutContext<'_, 'n, M> {
    fn cache_get(
        &self,
        node_id: taffy::NodeId,
        input: &taffy::LayoutInput,
    ) -> Option<taffy::LayoutOutput> {
        self.layout(node_id).cache.get(input)
    }

    fn cache_store(
        &mut self,
        node_id: taffy::NodeId,
        input: &taffy::LayoutInput,
        layout_output: taffy::LayoutOutput,
    ) {
        self.layout_mut(node_id)
            .cache
            .store(input, layout_output);
    }

    fn cache_clear(&mut self, node_id: taffy::NodeId) {
        self.layout_mut(node_id).cache.clear();
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::LayoutFlexboxContainer for LayoutContext<'_, 'n, M> {
    type FlexboxContainerStyle<'a>
    = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
    = &'a Style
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
// impl<'d, 'n, MeasureFunction> taffy::LayoutGridContainer for LayoutContext<'d, 'n, MeasureFunction>
// {
//     type GridContainerStyle<'a>
//     = &'a Style
//     where
//         Self: 'a;
//     type GridItemStyle<'a>
//     = &'a Style
//     where
//         Self: 'a;
//
//     fn get_grid_container_style(&self, node_id: taffy::NodeId) -> Self::GridContainerStyle<'_> {
//         taffy::LayoutPartialTree::get_core_container_style(self, node_id)
//     }
//
//     fn get_grid_child_style(&self, child_node_id: taffy::NodeId) -> Self::GridItemStyle<'_> {
//         taffy::LayoutPartialTree::get_core_container_style(self, child_node_id)
//     }
// }

impl<'n, M: MeasureFunction<'n>> taffy::LayoutBlockContainer for LayoutContext<'_, 'n, M> {
    type BlockContainerStyle<'a>
    = &'a Style
    where
        Self: 'a;
    type BlockItemStyle<'a>
    = &'a Style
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
        inputs: LayoutInput,
        block_ctx: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        // NOT `compute_block_layout` directly: that would force the block
        // algorithm onto every child of a block container regardless of its
        // display (flex containers, paragraphs, leaves), skipping the cache
        // and the hidden pass along the way.
        self.dispatch_layout(node_id, inputs, block_ctx)
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::RoundTree for LayoutContext<'_, 'n, M> {
    fn get_unrounded_layout(&self, node_id: taffy::NodeId) -> taffy::Layout {
        self.layout(node_id).unrounded
    }

    fn set_final_layout(&mut self, node_id: taffy::NodeId, layout: &taffy::Layout) {
        self.layout_mut(node_id).finalized = *layout;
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
        self.0
            .next()
            .map(|id| from_tree(id))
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


#[inline]
pub fn from_tree<K: Id>(id: K) -> taffy::NodeId {
    taffy::NodeId::new(id.data().as_ffi())
}

#[inline]
pub fn from_taffy<K: Id>(id: taffy::NodeId) -> K {
    slotmap::KeyData::from_ffi(u64::from(id)).into()
}