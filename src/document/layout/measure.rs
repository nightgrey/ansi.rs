use crate::{Display, ElementKind, LayoutContext, MeasureFunction, from_taffy};
use smallvec::SmallVec;
use taffy::{BlockContext, NodeId, TraversePartialTree};

pub fn measure_block<'d, 'n, M: MeasureFunction<'n>>(
    ctx: &mut LayoutContext<'d, 'n, M>,
    block_ctx: Option<&mut BlockContext<'_>>,
    id: NodeId,
    layout_input: taffy::LayoutInput,
) -> taffy::LayoutOutput {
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
        (Display::Block, true) => taffy::compute_block_layout(ctx, id, layout_input, block_ctx),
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
}
