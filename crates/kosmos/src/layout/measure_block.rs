use smallvec::SmallVec;
use taffy::{BlockContext, NodeId, TraversePartialTree};
use crate::{measure_inline, from_taffy, Display, ElementKind, LayoutContext, MeasureFunction};

pub fn measure_block<'d, 'n, M: MeasureFunction<'n>>(
    block_ctx: Option<&mut BlockContext<'_>>,
    ctx: &mut LayoutContext<'d, 'n, M>,
    node_id: NodeId,
    inputs: taffy::LayoutInput,
) -> taffy::LayoutOutput {
    let node_key = from_taffy(node_id);
    let has_children = ctx.child_count(node_id) > 0;

    // A paragraph is an inline formatting context: its span children
    // are text runs of one leaf measurement, not boxes. They get a
    // hidden (zeroed) layout so nothing downstream sees stale bounds.
    if matches!(ctx.tree[node_key].kind, ElementKind::Paragraph) {
        let children: SmallVec<taffy::NodeId, 8> = ctx.child_ids(node_id).collect();
        for child in children {
            taffy::compute_hidden_layout(ctx, child);
        }

        let runs: SmallVec<&str, 16> = ctx
            .tree
            .children(node_key)
            .filter_map(|child| match &ctx.tree[child].kind {
                ElementKind::Span(text) => Some(text.as_ref()),
                _ => None,
            })
            .collect();

        return taffy::compute_leaf_layout(
            inputs,
            &ctx.tree[node_key].style,
            |_, _| 0.0,
            |known_dimensions, available_space| {
                measure_inline(&runs, known_dimensions, available_space)
            },
        );
    }

    let node = &ctx.tree[node_key];
    let style = &node.style;

    // Dispatch to a layout algorithm based on the node's display style and whether the node has children or not.
    match (style.display, has_children) {
        (Display::None, _) => taffy::compute_hidden_layout(ctx, node_id),
        (Display::Block, true) => {
            taffy::compute_block_layout(ctx, node_id, inputs, block_ctx)
        }
        (Display::Flex, true) => taffy::compute_flexbox_layout(ctx, node_id, inputs),
        (_, false) | (Display::Inline, _) => taffy::compute_leaf_layout(
            inputs,
            style,
            |_, _| 0.0,
            |known_dimensions, available_space| {
                (ctx.measure_function)(known_dimensions, available_space, node_key, node)
            },
        ),
    }
}