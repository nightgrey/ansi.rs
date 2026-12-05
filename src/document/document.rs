use crate::PaintContext;
use crate::{
    BorderStyle, Element, ElementId, Layer, LayerId, Layers, Layout, LayoutContext, LayoutStyle,
    LayoutStyled, Length, PaintError, PaintSurface, Painter, Position, Space, Spacing,
};
use crate::{RenderError, RenderTarget, SurfaceRef};
use geometry::{Bounded, Point, Rect, Size, Union};
use maybe::Maybe;
use number::{Max, Zero};
use smallvec::SmallVec;
use std::ops::{Index, IndexMut};
use tree::{
    Ancestors, At, Children, Descendants, FollowingSiblings, Id, NodeEdge, PrecedingSiblings,
    Predecessors, ReverseTraverse, Secondary, Traverse, Tree,
};

/// A tree of styled elements with resolved geometry and a z-ordered layer table.
///
/// The layout engine (taffy) places boxes parent-relatively; `Document::place`
/// folds those into absolute origins once per measure. Layers reorder *paint*
/// only — an element's box stays in its parent's flow regardless of stratum.
#[derive(Debug, Clone)]
pub struct Document<'a> {
    /// The root element: a full-bleed div, always present.
    root_id: ElementId,
    /// The element tree.
    pub(crate) elements: Tree<ElementId, Element<'a>>,
    /// Resolved geometry per element.
    pub(crate) layouts: Secondary<ElementId, Layout>,
    /// The z-ordered layer table.
    pub(crate) layers: Layers,
}

impl<'a> Document<'a> {
    /// An empty document: a single full-bleed root div.
    #[must_use]
    pub fn new() -> Self {
        let mut elements = Tree::default();
        let mut layouts = Secondary::default();

        let root_id = elements.insert(Element::div().size(Length::MAX, Length::MAX));
        layouts.insert(root_id, Layout::default());

        Self {
            root_id,
            elements,
            layouts,
            layers: Layers::new(),
        }
    }

    // ── Accessors ──────────────────────────────────────────────────────────

    /// Root of the base layer (layer 0). Always present, never removable.
    pub fn root_id(&self) -> ElementId {
        self.root_id
    }

    /// The root element.
    pub fn root(&self) -> &Element<'a> {
        &self.elements[self.root_id]
    }

    /// The root element, mutable.
    pub fn root_mut(&mut self) -> &mut Element<'a> {
        &mut self.elements[self.root_id]
    }

    /// The element `id`, or `None` if it is not in the tree.
    pub fn get(&self, id: ElementId) -> Option<&Element<'a>> {
        self.elements.get(id)
    }

    /// The element `id`, mutable, or `None` if it is not in the tree.
    pub fn get_mut(&mut self, id: ElementId) -> Option<&mut Element<'a>> {
        self.elements.get_mut(id)
    }

    /// The resolved layout of `id`, or `None` if it is not in the tree.
    pub fn layout(&self, id: ElementId) -> Option<&Layout> {
        self.layouts.get(id)
    }

    /// The resolved layout of `id`, mutable, or `None` if it is not in the tree.
    pub fn layout_mut(&mut self, id: ElementId) -> Option<&mut Layout> {
        self.layouts.get_mut(id)
    }

    /// The layer `id`, or `None` if it is not in the table.
    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.get(id)
    }

    /// The layer `id`, mutable, or `None` if it is not in the table.
    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.get_mut(id)
    }

    // ── Mutations ──────────────────────────────────────────────────────────

    /// Appends a layer and returns its id.
    pub fn push_layer(&mut self, layer: Layer) -> LayerId {
        self.layers.push(layer)
    }

    /// Assigns `element` (and by extension its subtree) to `layer` for paint
    /// ordering. Does **not** move the element out of flow — pair with
    /// `position: Absolute` if the overlay must not displace siblings.
    pub fn assign(&mut self, element: ElementId, layer: LayerId) -> Option<LayerId> {
        self.layers.insert(element, layer)
    }

    /// The layer `element` paints in, resolved through ancestor assignments.
    pub fn layer_of(&self, element: ElementId) -> LayerId {
        self.layers.layer_of(element)
    }

    /// The elements resolved into `layer`, in tree order.
    pub fn elements_of(&self, layer: LayerId) -> &[ElementId] {
        self.layers.elements_of(layer)
    }

    /// Replaces the element at `id` and invalidates layout.
    pub fn set(&mut self, id: ElementId, node: Element<'a>) {
        self.elements.set(id, node);
        self.invalidate(id);
    }

    /// Transforms the style in place and invalidates layout.
    pub fn map_style(
        &mut self,
        id: ElementId,
        f: impl FnOnce(LayoutStyle) -> LayoutStyle,
    ) -> Option<&mut LayoutStyle> {
        let element = self.get_mut(id)?;
        element.style = f(element.style);
        self.invalidate(id);
        self.get_mut(id).map(|e| &mut e.style)
    }

    /// Transforms the whole element in place and invalidates layout.
    pub fn map(
        &mut self,
        id: ElementId,
        f: impl FnOnce(Element<'a>) -> Element<'a>,
    ) -> Option<&mut Element<'a>> {
        let element = self.get_mut(id)?;
        *element = f(element.clone());
        self.invalidate(id);
        self.get_mut(id)
    }

    /// Inserts `node` as a child of the root and returns its id.
    pub fn insert(&mut self, node: Element<'a>) -> ElementId {
        self.insert_at(node, At::Child(self.root_id))
    }

    /// Inserts `node` at `at` and returns its id.
    pub fn insert_at(&mut self, node: Element<'a>, at: At<ElementId>) -> ElementId {
        let id = self.elements.insert_at(node, at);
        self.layouts.insert(id, Layout::default());
        self.invalidate(id);
        id
    }

    /// Moves the element `id` to `at`, invalidating its old and new parents.
    pub fn move_to(&mut self, id: ElementId, at: At<ElementId>) {
        let source = self.elements.parent(id);
        self.elements.move_to(id, at);
        self.invalidate(id);
        if let Some(parent) = source {
            self.invalidate(parent);
        }
    }

    /// Clears cached layout for `id` and every ancestor. Taffy caches by
    /// subtree, so stale ancestor caches would embed this node's old size.
    pub fn invalidate(&mut self, id: ElementId) {
        let mut next = Some(id);
        while let Some(id) = next {
            if let Some(layout) = self.layouts.get_mut(id) {
                layout.cache.clear();
            }
            next = self.elements.parent(id);
        }
    }

    /// Drops all cached layout results.
    pub fn invalidate_all(&mut self) {
        for layout in self.layouts.values_mut() {
            layout.invalidate();
        }
    }

    /// Resets the document to a bare root element. Layer definitions survive;
    /// element assignments are discarded.
    pub fn clear(&mut self) {
        let root_id = self.root_id;
        let root = self.elements[root_id].clone();
        let mut root_layout = self.layouts[root_id].clone();
        root_layout.invalidate();

        self.elements.clear();
        self.layouts.clear();
        self.layers.detach();

        self.elements.set(root_id, root);
        self.layouts.set(root_id, root_layout);
    }

    // ── Tree navigation (delegated) ───────────────────────────────────────

    /// The parent of `id`, or `None` for the root.
    pub fn parent(&self, id: ElementId) -> Option<ElementId> {
        self.elements.parent(id)
    }

    /// The first child of `id`, if it has any.
    pub fn first_child(&self, id: ElementId) -> Option<ElementId> {
        self.elements.first_child(id)
    }

    /// The last child of `id`, if it has any.
    pub fn last_child(&self, id: ElementId) -> Option<ElementId> {
        self.elements.last_child(id)
    }

    /// The next sibling of `id`, if it has one.
    pub fn next_sibling(&self, id: ElementId) -> Option<ElementId> {
        self.elements.next_sibling(id)
    }

    /// The previous sibling of `id`, if it has one.
    pub fn prev_sibling(&self, id: ElementId) -> Option<ElementId> {
        self.elements.prev_sibling(id)
    }

    /// `true` when `id` has no children.
    pub fn is_leaf(&self, id: ElementId) -> bool {
        self.elements.is_leaf(id)
    }

    /// `true` when `id` is a direct child of the root.
    pub fn is_top_level(&self, id: ElementId) -> bool {
        self.elements.is_top_level(id)
    }

    /// Iterate the children of `id`.
    pub fn children(&self, id: ElementId) -> Children<'_, ElementId, Element<'a>> {
        self.elements.children(id)
    }

    /// Iterate `id` and everything below it, depth-first.
    pub fn descendants(&self, id: ElementId) -> Descendants<'_, ElementId, Element<'a>> {
        self.elements.descendants(id)
    }

    /// Iterate `id`'s parents up to the root.
    pub fn ancestors(&self, id: ElementId) -> Ancestors<'_, ElementId, Element<'a>> {
        self.elements.ancestors(id)
    }

    /// Iterate the nodes that precede `id` in tree order.
    pub fn predecessors(&self, id: ElementId) -> Predecessors<'_, ElementId, Element<'a>> {
        self.elements.predecessors(id)
    }

    /// Iterate the siblings after `id` (excluding `id` itself).
    pub fn following_siblings(
        &self,
        id: ElementId,
    ) -> FollowingSiblings<'_, ElementId, Element<'a>> {
        self.elements.following_siblings(id)
    }

    /// Iterate the siblings before `id` (excluding `id` itself).
    pub fn preceding_siblings(
        &self,
        id: ElementId,
    ) -> PrecedingSiblings<'_, ElementId, Element<'a>> {
        self.elements.preceding_siblings(id)
    }

    /// Iterate `id`'s subtree as enter/leave edges, depth-first.
    pub fn traverse(&self, id: ElementId) -> Traverse<'_, ElementId, Element<'a>> {
        self.elements.traverse(id)
    }

    /// Iterate `id`'s subtree as enter/leave edges, depth-first, children in
    /// reverse order.
    pub fn reverse_traverse(&self, id: ElementId) -> ReverseTraverse<'_, ElementId, Element<'a>> {
        self.elements.reverse_traverse(id)
    }

    // ── Layout ─────────────────────────────────────────────────────────────

    /// Runs taffy, then folds parent-relative origins into absolute screen
    /// coordinates and resolves each layer's bounding rect.
    ///
    /// Returns the root's content size in cells.
    pub fn measure(&mut self, space: Spacing) -> Result<Size, RenderError> {
        LayoutContext::new(
            &mut self.elements,
            &mut self.layouts,
            |known, available, _id, style| Self::measure_node(known, available, style),
        )
        .measure(self.root_id, space);

        self.place();
        self.resolve_layer_bounds();

        Ok(self
            .layouts
            .get(self.root_id)
            .map_or(Size::ZERO, |l| l.content_bounds().size()))
    }

    /// Folds taffy's parent-relative offsets into absolute origins.
    /// Runs at the end of [`measure`] so every consumer (hit-test, layer
    /// clips, input routing) reads screen coordinates without re-deriving.
    fn place(&mut self) {
        let Self {
            root_id,
            elements,
            layouts,
            ..
        } = self;

        let mut origin = Point::ZERO;
        // Depth-first; 16 slots covers any tree a terminal displays.
        let mut stack: SmallVec<Point, 16> = SmallVec::new();

        for edge in elements.traverse(*root_id) {
            match edge {
                NodeEdge::Start(id) => {
                    stack.push(origin);
                    if let Some(layout) = layouts.get_mut(id) {
                        origin += layout.local_origin();
                        layout.origin = origin;
                    }
                }
                NodeEdge::End(_) => {
                    origin = stack.pop().unwrap_or_default();
                }
            }
        }
    }

    /// Recomputes each layer's bounding rect from its members' absolute boxes.
    fn resolve_layer_bounds(&mut self) {
        let Self {
            root_id,
            elements,
            layouts,
            layers,
            ..
        } = self;

        layers.reindex(elements, *root_id);

        for i in 0..layers.len() {
            if let Some(layer) = layers.get_mut(LayerId::from(i)) {
                layer.bounds = Rect::default();
            }
        }

        for edge in elements.traverse(*root_id) {
            let NodeEdge::Start(id) = edge else { continue };
            let Some(layout) = layouts.get(id) else {
                continue;
            };
            // A layer's bounds is the union of the border boxes of the
            // elements *assigned* to it. In-flow descendants inherit the
            // assignment and paint into it, so count them too; an out-of-flow
            // child positioned beyond its assigned ancestor is its own
            // overlay and does not widen the layer's rect.
            if layers.is_assigned(id) || elements[id].style().position != Position::Absolute {
                let bounds = layout.border_bounds();
                if let Some(layer) = layers.get_mut(layers.layer_of(id)) {
                    layer.bounds = layer.bounds.union(&bounds);
                }
            }
        }
    }

    /// Intrinsic size of a node: zero across the board until the text engine
    /// lands, at which point spans will report their measured text size and
    /// containers will keep returning zero (taffy sizes them from children).
    fn measure_node(
        known: taffy::Size<Option<f32>>,
        available: taffy::Size<taffy::AvailableSpace>,
        _node: &Element<'_>,
    ) -> taffy::Size<f32> {
        taffy::Size::ZERO
    }

    // ── Paint ──────────────────────────────────────────────────────────────

    /// Paints the laid-out document into `ctx`.
    ///
    /// Layers paint in z-order (base first). Each pass is a full tree walk
    /// that draws only the elements resolved into that layer, so translation,
    /// clipping and style inheritance accumulate naturally. A document with
    /// no extra layers takes a single walk with no per-element check.
    pub fn paint_into(&self, ctx: &mut impl PaintContext) -> Result<(), PaintError> {
        // A document owns the whole frame it paints into: clear before laying
        // down this frame so cells the new frame no longer covers don't survive
        // from the one before.
        ctx.clear()?;

        // `None` means "draw everything" — the single-layer fast path.
        let passes = self
            .layers
            .order()
            .iter()
            .copied()
            .filter(|&id| self.layers.get(id).is_some_and(|l| l.visible));

        if self.layers.len() > 1 {
            for layer in passes {
                self.paint_node(ctx, self.root_id, LayoutStyle::DEFAULT, Some(layer))?;
            }
        } else {
            self.paint_node(ctx, self.root_id, LayoutStyle::DEFAULT, None)?;
        }

        Ok(())
    }

    /// Recursively paints `id` and its subtree. `layer` is `None` to draw
    /// every node, or `Some(l)` to draw only nodes resolved into `l`.
    fn paint_node(
        &self,
        ctx: &mut impl PaintContext,
        id: ElementId,
        parent_style: LayoutStyle,
        layer: Option<LayerId>,
    ) -> Result<(), PaintError> {
        let node = &self[id];
        let draws = layer.is_none_or(|l| self.layer_of(id) == l);
        let computed = &self.layouts[id];

        let border_bounds = computed.local_border_bounds();
        let content_bounds = computed.local_content_bounds();
        let local_bounds = border_bounds.size();
        let style = node.style.inherit(&parent_style);

        ctx.with(|outer_ctx| {
            outer_ctx
                .translate(border_bounds.min)
                .clip(border_bounds.size());

            if draws {
                if let Some(color) = style.background
                    && !color.is_none()
                {
                    outer_ctx.fill(local_bounds, color.background())?;
                }
                if node.border != BorderStyle::None {
                    outer_ctx.with(|border_ctx| {
                        border_ctx.border(local_bounds, node.border, style)?;
                        Ok(())
                    })?;
                }
            }

            outer_ctx.with(|content_ctx| {
                content_ctx
                    .clip(content_bounds - border_bounds.min)
                    .fill(content_bounds - border_bounds.min, style)?;

                for child in self.children(id) {
                    self.paint_node(content_ctx, child, style, layer)?;
                }

                Ok::<(), PaintError>(())
            })
        })?;

        Ok(())
    }
}

impl<'a> Default for Document<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Index<ElementId> for Document<'a> {
    type Output = Element<'a>;
    fn index(&self, index: ElementId) -> &Self::Output {
        &self.elements[index]
    }
}

impl<'a> IndexMut<ElementId> for Document<'a> {
    fn index_mut(&mut self, index: ElementId) -> &mut Self::Output {
        &mut self.elements[index]
    }
}

impl Index<LayerId> for Document<'_> {
    type Output = Layer;
    fn index(&self, index: LayerId) -> &Self::Output {
        &self.layers[index]
    }
}

impl IndexMut<LayerId> for Document<'_> {
    fn index_mut(&mut self, index: LayerId) -> &mut Self::Output {
        &mut self.layers[index]
    }
}

impl RenderTarget for Document<'_> {
    fn measure(&mut self, ctx: Spacing) -> Result<Size, RenderError> {
        Document::measure(self, ctx)
    }

    fn paint(&mut self, painter: &mut Painter<SurfaceRef>) -> Result<(), RenderError> {
        Document::paint_into(self, painter)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Buffer, Space, Surface};
    use geometry::Contains;

    /// Measures `doc` at `width × height` and paints the frame (into a
    /// throwaway command list), so origins, bounds and layer rects are
    /// resolved exactly as in a real frame.
    fn measure(document: &mut Document<'_>, width: u16, height: u16) {
        document
            .measure(Size::new(Space::Value(width), Space::Value(height)))
            .unwrap();
        let mut surface = Surface {
            buffer: Buffer::new(width, height),
            arena: Arena::new(),
        };
        document
            .paint_into(&mut Painter::new(&mut surface))
            .unwrap();
    }

    /// Two absolutely-positioned spans on the same cells. The one that
    /// painted last is what row 0 reads back.
    fn stacked(doc: &mut Document<'static>) -> (ElementId, ElementId) {
        let a = doc.insert(Element::span("aaaa").absolute().top(0).left(0));
        let b = doc.insert(Element::span("bbbb").absolute().top(0).left(0));
        (a, b)
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn without_layers_the_later_sibling_wins() {
        let mut doc = Document::new();
        stacked(&mut doc);
        measure(&mut doc, 8, 3);
        // Row 0 must read back "bbbb    " once spans measure and the
        // recorded commands are applied to a buffer.
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn a_higher_layer_paints_over_a_later_sibling() {
        let mut doc = Document::new();
        let (a, _) = stacked(&mut doc);
        let top = doc.push_layer(Layer::new().z(10));
        doc.assign(a, top);
        measure(&mut doc, 8, 3);
        // Row 0 must read back "aaaa    " once spans measure and the
        // recorded commands are applied to a buffer.
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn a_negative_layer_paints_under_the_base() {
        let mut doc = Document::new();
        let (_, b) = stacked(&mut doc);
        let below = doc.push_layer(Layer::new().z(-10));
        doc.assign(b, below);
        measure(&mut doc, 8, 3);
        // Row 0 must read back "aaaa    " once spans measure and the
        // recorded commands are applied to a buffer.
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn a_hidden_layer_does_not_paint() {
        let mut doc = Document::new();
        let (a, _) = stacked(&mut doc);
        let top = doc.push_layer(Layer::new().z(10).hidden());
        doc.assign(a, top);
        measure(&mut doc, 8, 3);
        // Row 0 must read back "bbbb    " once spans measure and the
        // recorded commands are applied to a buffer.
    }

    #[test]
    fn assignment_is_inherited_by_the_subtree() {
        let mut doc = Document::new();
        let parent = doc.insert(Element::div());
        let child = doc.insert_at(Element::span("x"), At::Child(parent));
        let leaf = doc.insert_at(Element::span("y"), At::Child(child));
        let top = doc.push_layer(Layer::new().z(1));
        doc.assign(parent, top);

        measure(&mut doc, 8, 3);

        assert_eq!(doc.elements_of(top), [parent, child, leaf]);
        assert_eq!(doc.layer_of(leaf), top);
        assert_eq!(doc.layer_of(doc.root_id()), Layers::root());
        assert_eq!(doc.elements_of(Layers::root()), [doc.root_id()]);
    }

    #[test]
    fn a_nested_assignment_overrides_then_restores() {
        let mut doc = Document::new();
        let outer_box = doc.insert(Element::div());
        let inner_box = doc.insert_at(Element::div(), At::Child(outer_box));
        let after = doc.insert_at(Element::span("z"), At::Child(outer_box));

        let outer = doc.push_layer(Layer::new().z(1));
        let inner = doc.push_layer(Layer::new().z(2));
        doc.assign(outer_box, outer);
        doc.assign(inner_box, inner);

        measure(&mut doc, 8, 3);

        assert_eq!(doc.elements_of(outer), [outer_box, after]);
        assert_eq!(doc.elements_of(inner), [inner_box]);
    }

    /// Three nested boxes with border+padding so no two share an origin.
    fn nested(doc: &mut Document<'static>) -> [ElementId; 3] {
        doc.map(doc.root_id(), |div| div.border(BorderStyle::Solid).p(1));
        let outer = doc.insert(Element::div().w(20).h(6).border(BorderStyle::Solid).p(1));
        let mid = doc.insert_at(
            Element::div().w(14).h(3).border(BorderStyle::Solid),
            At::Child(outer),
        );
        let leaf = doc.insert_at(Element::span("x"), At::Child(mid));
        [outer, mid, leaf]
    }

    #[test]
    fn absolute_origin_is_the_accumulated_local_origin() {
        let mut doc = Document::new();
        let ids = nested(&mut doc);
        measure(&mut doc, 30, 12);

        let root = doc.layout(doc.root_id()).unwrap();
        assert_eq!(root.origin(), Point::ZERO);
        assert_eq!(root.border_bounds(), root.local_border_bounds());

        for id in ids {
            let parent = doc.parent(id).unwrap();
            let expected =
                doc.layout(parent).unwrap().origin() + doc.layout(id).unwrap().local_origin();
            assert_eq!(doc.layout(id).unwrap().origin(), expected, "{id:?}");
        }

        let leaf = doc.layout(ids[2]).unwrap();
        assert!(leaf.origin().x >= 3 && leaf.origin().y >= 3, "{leaf:?}");
    }

    #[test]
    fn local_and_absolute_differ_only_by_origin() {
        let mut doc = Document::new();
        let ids = nested(&mut doc);
        measure(&mut doc, 30, 12);

        for id in ids {
            let l = doc.layout(id).unwrap();
            assert_eq!(
                l.border_bounds().size(),
                l.local_border_bounds().size(),
                "{id:?}"
            );
            assert_eq!(
                l.content_bounds().size(),
                l.local_content_bounds().size(),
                "{id:?}"
            );
            assert_eq!(
                l.content_bounds().min - l.border_bounds().min,
                l.local_content_bounds().min - l.local_border_bounds().min,
                "{id:?}",
            );
        }
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn a_layout_hit_tests_in_screen_coordinates() {
        let mut doc = Document::new();
        let [outer, _, leaf] = nested(&mut doc);
        measure(&mut doc, 30, 12);

        let _box = doc.layout(leaf).unwrap();
        let origin = _box.origin();
        assert!(_box.contains(origin));
        assert!(!_box.contains(Point::new(0, 0)), "{_box:?}");
        assert!(doc.layout(outer).unwrap().contains(origin));
    }

    #[test]
    fn layer_bounds_are_absolute() {
        let mut doc = Document::new();
        let _box = doc.insert(Element::div().absolute().top(2).left(3).w(4).h(2));
        doc.insert_at(
            Element::div().absolute().top(1).left(1).w(1).h(1),
            At::Child(_box),
        );
        let top = doc.push_layer(Layer::new().z(1));
        doc.assign(_box, top);

        measure(&mut doc, 16, 8);

        assert_eq!(doc.layer(top).unwrap().bounds(), Rect::new(3, 2, 4, 2));
    }
}
