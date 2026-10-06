use crate::{
    Border, Element, ElementId, ElementKind, Layer, LayerId, Layers, Layout, LayoutContext, Length, PaintError, PaintSurface,
    Painter, Space, Spacing, Style, Stylize,
};
use crate::RenderError;
use geometry::{Bounded, Point, Rect, Size, Union};
use number::{Max, Zero};
use smallvec::SmallVec;
use std::ops::{Index, IndexMut};
use tree::{
    Ancestors, At, Children, Descendants, FollowingSiblings, Id, NodeEdge, PrecedingSiblings,
    Predecessors, ReverseTraverse, Secondary, Traverse, Tree,
};

/// A tree of styled elements with resolved geometry and a z-ordered layer table.
///
/// The layout engine (taffy) places boxes parent-relatively; [`Document::place`]
/// folds those into absolute origins once per measure. Layers reorder *paint*
/// only — an element's box stays in its parent's flow regardless of stratum.
#[derive(Debug, Clone)]
pub struct Document<'a> {
    root_id: ElementId,
    pub(crate) elements: Tree<ElementId, Element<'a>>,
    pub(crate) layouts: Secondary<ElementId, Layout>,
    pub(crate) layers: Layers,
}

impl<'a> Document<'a> {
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

    pub fn root(&self) -> &Element<'a> {
        &self.elements[self.root_id]
    }

    pub fn root_mut(&mut self) -> &mut Element<'a> {
        &mut self.elements[self.root_id]
    }

    pub fn get(&self, id: ElementId) -> Option<&Element<'a>> {
        self.elements.get(id)
    }

    pub fn get_mut(&mut self, id: ElementId) -> Option<&mut Element<'a>> {
        self.elements.get_mut(id)
    }

    pub fn layout(&self, id: ElementId) -> Option<&Layout> {
        self.layouts.get(id)
    }

    pub fn layout_mut(&mut self, id: ElementId) -> Option<&mut Layout> {
        self.layouts.get_mut(id)
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.get(id)
    }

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

    pub fn elements_of(&self, layer: LayerId) -> &[ElementId] {
        self.layers.elements_of(layer)
    }

    pub fn set(&mut self, id: ElementId, node: Element<'a>) {
        self.elements.set(id, node);
        self.invalidate(id);
    }

    /// Transforms the style in place and invalidates layout.
    pub fn map_style(&mut self, id: ElementId, f: impl FnOnce(Style) -> Style) -> Option<&mut Style> {
        let element = self.get_mut(id)?;
        element.style = f(element.style);
        self.invalidate(id);
        self.get_mut(id).map(|e| &mut e.style)
    }

    /// Transforms the whole element in place and invalidates layout.
    pub fn map(&mut self, id: ElementId, f: impl FnOnce(Element<'a>) -> Element<'a>) -> Option<&mut Element<'a>> {
        let element = self.get_mut(id)?;
        *element = f(element.clone());
        self.invalidate(id);
        self.get_mut(id)
    }

    pub fn insert(&mut self, node: Element<'a>) -> ElementId {
        self.insert_at(node, At::Child(self.root_id))
    }

    pub fn insert_at(&mut self, node: Element<'a>, at: At<ElementId>) -> ElementId {
        let id = self.elements.insert_at(node, at);
        self.layouts.insert(id, Layout::default());
        self.invalidate(id);
        id
    }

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

    pub fn parent(&self, id: ElementId) -> Option<ElementId> {
        self.elements.parent(id)
    }

    pub fn first_child(&self, id: ElementId) -> Option<ElementId> {
        self.elements.first_child(id)
    }

    pub fn last_child(&self, id: ElementId) -> Option<ElementId> {
        self.elements.last_child(id)
    }

    pub fn next_sibling(&self, id: ElementId) -> Option<ElementId> {
        self.elements.next_sibling(id)
    }

    pub fn prev_sibling(&self, id: ElementId) -> Option<ElementId> {
        self.elements.prev_sibling(id)
    }

    pub fn is_leaf(&self, id: ElementId) -> bool {
        self.elements.is_leaf(id)
    }

    pub fn is_top_level(&self, id: ElementId) -> bool {
        self.elements.is_top_level(id)
    }

    pub fn children(&self, id: ElementId) -> Children<'_, ElementId, Element<'a>> {
        self.elements.children(id)
    }

    pub fn descendants(&self, id: ElementId) -> Descendants<'_, ElementId, Element<'a>> {
        self.elements.descendants(id)
    }

    pub fn ancestors(&self, id: ElementId) -> Ancestors<'_, ElementId, Element<'a>> {
        self.elements.ancestors(id)
    }

    pub fn predecessors(&self, id: ElementId) -> Predecessors<'_, ElementId, Element<'a>> {
        self.elements.predecessors(id)
    }

    pub fn following_siblings(&self, id: ElementId) -> FollowingSiblings<'_, ElementId, Element<'a>> {
        self.elements.following_siblings(id)
    }

    pub fn preceding_siblings(&self, id: ElementId) -> PrecedingSiblings<'_, ElementId, Element<'a>> {
        self.elements.preceding_siblings(id)
    }

    pub fn traverse(&self, id: ElementId) -> Traverse<'_, ElementId, Element<'a>> {
        self.elements.traverse(id)
    }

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
            let Some(layout) = layouts.get(id) else { continue };
            let bounds = layout.border_bounds();
            if let Some(layer) = layers.get_mut(layers.layer_of(id)) {
                layer.bounds = layer.bounds.union(&bounds);
            }
        }
    }

    /// Intrinsic size of a leaf. Containers return zero; taffy sizes them
    /// from children.
    fn measure_node(
        known: taffy::Size<Option<f32>>,
        available: taffy::Size<taffy::AvailableSpace>,
        node: &Element<'_>,
    ) -> taffy::Size<f32> {
        match &node.kind {
            ElementKind::Div | ElementKind::Paragraph => taffy::Size::ZERO,
            _ => taffy::Size::ZERO,
        }
    }

    // ── Paint ──────────────────────────────────────────────────────────────

    /// Paints the laid-out document into `ctx`.
    ///
    /// Layers paint in z-order (base first). Each pass is a full tree walk
    /// that draws only the elements resolved into that layer, so translation,
    /// clipping and style inheritance accumulate naturally. A document with
    /// no extra layers takes a single walk with no per-element check.
    pub fn paint_into(&self, ctx: &mut Painter<impl PaintSurface>) -> Result<(), PaintError> {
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
                self.paint_node(ctx, self.root_id, Style::DEFAULT, Some(layer))?;
            }
        } else {
            self.paint_node(ctx, self.root_id, Style::DEFAULT, None)?;
        }

        Ok(())
    }

    /// Recursively paints `id` and its subtree. `layer` is `None` to draw
    /// every node, or `Some(l)` to draw only nodes resolved into `l`.
    fn paint_node(
        &self,
        ctx: &mut Painter<impl PaintSurface>,
        id: ElementId,
        parent_style: Style,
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
            outer_ctx.translate(border_bounds.min)
                .intersect(Rect::from(border_bounds.size()));
    
            if draws {
                if matches!(style.background, Some(bg) if bg != ansi::Color::None) {
                    outer_ctx.fill(local_bounds)?;
                }
                if node.border != Border::None {
                    outer_ctx.with(|border_ctx| {
                        border_ctx.style(style).border(local_bounds, node.border)?;
                        Ok(())
                    })?;
                }
            }
    
            outer_ctx.with(|content_ctx| {
                content_ctx.intersect(content_bounds - border_bounds.min).style(style).fill(content_bounds - border_bounds.min)?;

                match &node.kind {
                    _ => {
                        for child in self.children(id) {
                            self.paint_node(content_ctx, child, style, layer)?;
                        }
                    }
                };
                
                Ok(())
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

// ── Tests ─────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Buffer, CommandSurface, Space};
    use geometry::Contains;

    fn render_row0(doc: &mut Document<'_>, width: u16, height: u16) -> String {
        let mut buffer = Buffer::new(width, height);
        let mut arena = Arena::new();
        doc.measure(Size::new(Space::Value(width), Space::Value(height)));
        let mut commands = Vec::new();
        doc.paint_into(&mut Painter::new(CommandSurface {
            commands: &mut commands,
            arena: &mut arena,
        })).unwrap();

        (0..width)
            .map(|x| {
                arena
                    .get(buffer[Point::new(x, 0)].grapheme())
                    .and_then(|g| g.chars().next())
                    .unwrap_or(' ')
            })
            .collect()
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
        assert_eq!(render_row0(&mut doc, 8, 3), "bbbb    ");
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn a_higher_layer_paints_over_a_later_sibling() {
        let mut doc = Document::new();
        let (a, _) = stacked(&mut doc);
        let top = doc.push_layer(Layer::new().z(10));
        doc.assign(a, top);
        assert_eq!(render_row0(&mut doc, 8, 3), "aaaa    ");
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn a_negative_layer_paints_under_the_base() {
        let mut doc = Document::new();
        let (_, b) = stacked(&mut doc);
        let below = doc.push_layer(Layer::new().z(-10));
        doc.assign(b, below);
        assert_eq!(render_row0(&mut doc, 8, 3), "aaaa    ");
    }

    #[ignore = "spans measure 0 until the text engine lands"]
    #[test]
    fn a_hidden_layer_does_not_paint() {
        let mut doc = Document::new();
        let (a, _) = stacked(&mut doc);
        let top = doc.push_layer(Layer::new().z(10).hidden());
        doc.assign(a, top);
        assert_eq!(render_row0(&mut doc, 8, 3), "bbbb    ");
    }

    #[test]
    fn assignment_is_inherited_by_the_subtree() {
        let mut doc = Document::new();
        let parent = doc.insert(Element::div());
        let child = doc.insert_at(Element::span("x"), At::Child(parent));
        let leaf = doc.insert_at(Element::span("y"), At::Child(child));
        let top = doc.push_layer(Layer::new().z(1));
        doc.assign(parent, top);

        render_row0(&mut doc, 8, 3);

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

        render_row0(&mut doc, 8, 3);

        assert_eq!(doc.elements_of(outer), [outer_box, after]);
        assert_eq!(doc.elements_of(inner), [inner_box]);
    }

    /// Three nested boxes with border+padding so no two share an origin.
    fn nested(doc: &mut Document<'static>) -> [ElementId; 3] {
        doc.map(doc.root_id(), |div| div.border(Border::Solid).p(1));
        let outer = doc.insert(Element::div().w(20).h(6).border(Border::Solid).p(1));
        let mid = doc.insert_at(
            Element::div().w(14).h(3).border(Border::Solid),
            At::Child(outer),
        );
        let leaf = doc.insert_at(Element::span("x"), At::Child(mid));
        [outer, mid, leaf]
    }

    #[test]
    fn absolute_origin_is_the_accumulated_local_origin() {
        let mut doc = Document::new();
        let ids = nested(&mut doc);
        render_row0(&mut doc, 30, 12);

        let root = doc.layout(doc.root_id()).unwrap();
        assert_eq!(root.origin(), Point::ZERO);
        assert_eq!(root.border_bounds(), root.local_border_bounds());

        for id in ids {
            let parent = doc.parent(id).unwrap();
            let expected = doc.layout(parent).unwrap().origin()
                + doc.layout(id).unwrap().local_origin();
            assert_eq!(doc.layout(id).unwrap().origin(), expected, "{id:?}");
        }

        let leaf = doc.layout(ids[2]).unwrap();
        assert!(leaf.origin().x >= 3 && leaf.origin().y >= 3, "{leaf:?}");
    }

    #[test]
    fn local_and_absolute_differ_only_by_origin() {
        let mut doc = Document::new();
        let ids = nested(&mut doc);
        render_row0(&mut doc, 30, 12);

        for id in ids {
            let l = doc.layout(id).unwrap();
            assert_eq!(l.border_bounds().size(), l.local_border_bounds().size(), "{id:?}");
            assert_eq!(l.content_bounds().size(), l.local_content_bounds().size(), "{id:?}");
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
        render_row0(&mut doc, 30, 12);

        let _box = doc.layout(leaf).unwrap();
        let origin = _box.origin();
        assert!(_box.contains(&origin));
        assert!(!_box.contains(&Point::new(0, 0)), "{_box:?}");
        assert!(doc.layout(outer).unwrap().contains(&origin));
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

        render_row0(&mut doc, 16, 8);

        assert_eq!(doc.layer(top).unwrap().bounds(), Rect::bounds(3, 2, 4, 2));
    }
}
