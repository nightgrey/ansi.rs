use super::measure_block;
use crate::{Display, Element, ElementId, ElementKind, Layout, Position, Space, Spacing, Style};
use compact_str::CompactString;
use taffy::{DetailedLayoutInfo, NodeId};
use tree::{Id, Secondary, Tree};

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

        let output = taffy::compute_cached_layout(self, node_id, inputs, |ctx, node_id, inputs| {
            measure_block(ctx, block_ctx, node_id, inputs)
        });

        // Absolute origins are *not* accumulated here. `compute` is re-entered
        // recursively by taffy and has no subtree-exit hook to unwind a stack
        // at, so accumulation belongs in a traversal after layout — see
        // `Document::place`.
        output
    }

    /// Prints taffy's tree of `root` for debugging.
    pub(crate) fn print_tree(&mut self, root: ElementId) {
        taffy::util::print_tree(self, from_tree(root));
    }

    fn style(&self, id: taffy::NodeId) -> &Style {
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
    fn is_out_of_flow(&self, node_id: NodeId) -> bool {
        let node = self.node(node_id);
        node.style.position == Position::Absolute && node.style.display != Display::None
    }

    #[inline(always)]
    fn hoisted_child_count(&self, node_id: NodeId) -> usize {
        self.nodes.children(from_taffy(node_id)).count()
    }

    #[inline(always)]
    fn get_hoisted_child_id(&self, node_id: NodeId, index: usize) -> NodeId {
        self.nodes
            .children(from_taffy(node_id))
            .nth(index)
            .map(from_tree)
            .unwrap()
    }
}

impl<'n, M: MeasureFunction<'n>> taffy::LayoutContainingBlock for LayoutContext<'_, 'n, M> {
    type OofItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    #[inline(always)]
    fn get_oof_item_style(&self, node_id: NodeId) -> Self::OofItemStyle<'_> {
        self.style(node_id)
    }

    #[inline(always)]
    fn clear_hoisted_children(&mut self, node_id: NodeId) {
        todo!()
        // self.node(node_id).hoisted_children.clear();
    }

    #[inline(always)]
    fn add_hoisted_children(&mut self, node_id: NodeId, hoisted: &[NodeId]) {
        todo!()
        // self.node(node_id).hoisted_children.extend_from_slice(hoisted);
    }

    #[inline(always)]
    fn get_detailed_layout_info(&self, node_id: NodeId) -> &DetailedLayoutInfo<Self::CustomIdent> {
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
