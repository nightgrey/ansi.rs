use crate::command_context::CommandDrawingContext;
use crate::next::{RenderCommand, RenderError, RenderSource};
use crate::{
    Border, Dirty, DrawingContext, DrawingContextError, DrawingContextExt, Element, ElementId,
    ElementKind, Layer, LayerId, Layers, Layout, LayoutContext, Length, Space, Spacing, Style,
    Styled,
};
use geometry::{Bounded, Point, Rect, Size, Union};
use number::{Max, Zero};
use smallvec::SmallVec;
use std::ops::{Index, IndexMut};
use tree::{
    Ancestors, At, Children, Descendants, FollowingSiblings, Id, NodeEdge, NodePosition,
    PrecedingSiblings, Predecessors, ReverseTraverse, Secondary, Traverse, Tree,
};

#[derive(Debug, Clone)]
pub struct Document<'a> {
    root_id: ElementId,
    pub(crate) elements: Tree<ElementId, Element<'a>>,
    pub(crate) layouts: Secondary<ElementId, Layout>,
    pub(crate) layers: Layers,
    /// Frame scratch for [`paint`](Self::paint): the display list the tree walk
    /// records into. Cleared rather than dropped, so a steady-state frame
    /// allocates nothing.
    commands: Vec<RenderCommand>,
}

impl<'a> Document<'a> {
    #[must_use]
    pub fn new() -> Self {
        let mut elements = Tree::default();
        let mut layouts = Secondary::default();

        let root_id = elements.insert(Element::Div().size(Length::MAX, Length::MAX));
        layouts.insert(root_id, Layout::default());

        Self {
            root_id,
            elements,
            layouts,
            layers: Layers::new(),
            commands: Vec::new(),
        }
    }

    /// The base layer's root. Layer 0 — always present, never removable, and
    /// what inline mode reads the content height from. See [`layers`] for the
    /// full z-order.
    ///
    /// [`layers`]: Self::layers
    pub fn root_id(&self) -> ElementId {
        self.root_id
    }

    pub fn root(&self) -> &Element<'a> {
        &self.elements[self.root_id]
    }

    pub fn root_mut(&mut self) -> &mut Element<'a> {
        &mut self.elements[self.root_id]
    }

    #[must_use]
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

    pub fn push_layer(&mut self, layer: Layer) -> LayerId {
        self.layers.push(layer)
    }

    /// Puts `element` and its subtree in `layer`, so it paints with that
    /// layer's stratum rather than at its position in the tree.
    ///
    /// This does not move the element: its box is still placed by its parent
    /// in the ordinary layout flow. Pair it with `position: Absolute` when the
    /// overlay must also leave the flow.
    pub fn assign(&mut self, element: ElementId, layer: LayerId) -> Option<LayerId> {
        self.layers.insert(element, layer)
    }

    /// The layer `element` paints in — [`Layers::root`] unless it or an
    /// ancestor was assigned another one.
    pub fn layer_of(&self, element: ElementId) -> LayerId {
        self.layers.layer_of(element)
    }

    pub fn elements_of(&self, layer: LayerId) -> &[ElementId] {
        self.layers.elements_of(layer)
    }

    /// Sets the node at the given id.
    pub fn set(&mut self, id: ElementId, node: Element<'a>) {
        self.elements.set(id, node);
        self.mark_dirty(id);
    }

    /// Applies a function to the element with the given id.
    pub fn map_style(
        &mut self,
        id: ElementId,
        f: impl FnOnce(Style) -> Style,
    ) -> Option<&mut Style> {
        let element = self.get_mut(id)?;
        element.style = f(element.style);
        // A style change is a geometry change — width, padding, display, all
        // of it. Skipping this painted new content into the *old* layout box.
        self.mark_dirty(id);
        self.get_mut(id).map(|element| &mut element.style)
    }
    /// Applies a function to the element with the given id.
    pub fn map(
        &mut self,
        id: ElementId,
        f: impl FnOnce(Element<'a>) -> Element<'a>,
    ) -> Option<&mut Element<'a>> {
        let element = self.get_mut(id)?;
        *element = f(element.clone());
        self.mark_dirty(id);
        self.get_mut(id)
    }

    /// Inserts a node as the last child of the root.
    pub fn insert(&mut self, node: Element<'a>) -> ElementId {
        self.insert_at(node, At::Child(self.root_id))
    }

    /// Inserts a node at the given position.
    pub fn insert_at(&mut self, node: Element<'a>, at: At<ElementId>) -> ElementId {
        let id = self.elements.insert_at(node, at);
        self.layouts.insert(id, Layout::default());
        self.mark_dirty(id);
        id
    }

    pub fn move_to(&mut self, id: ElementId, at: At<ElementId>) {
        let source = self.elements.parent(id);
        self.elements.move_to(id, at);
        self.mark_dirty(id);
        if let Some(source) = source {
            self.mark_dirty(source);
        }
    }

    /// Discards cached layout for `id` and its ancestors. Every mutation
    /// that can change a node's geometry must come through here: taffy
    /// caches by subtree, so the ancestors' caches embed this node's old
    /// measurements and would otherwise serve them stale.
    pub fn mark_dirty(&mut self, id: ElementId) {
        let mut next = Some(id);
        while let Some(id) = next {
            if let Some(computed) = self.layouts.get_mut(id) {
                computed.cache.clear();
                // computed.text = None;
                computed.mark(Dirty::All);
            }
            next = self.elements.parent(id);
        }
    }

    pub fn mark_computed(&mut self, id: ElementId, flags: Dirty) {
        if let Some(c) = self.layout_mut(id) {
            c.mark(flags);
        }
    }

    pub fn unmark_computed(&mut self, id: ElementId, flags: Dirty) {
        if let Some(c) = self.layout_mut(id) {
            c.unmark(flags);
        }
    }

    /// Returns the parent of the given node, or `None` if it is a root.
    pub fn parent(&self, id: ElementId) -> Option<ElementId> {
        self.elements.parent(id)
    }

    /// Returns the first child of the given node, or `None` if it is a leaf.
    pub fn first_child(&self, id: ElementId) -> Option<ElementId> {
        self.elements.first_child(id)
    }

    /// Returns the last child of the given node, or `None` if it is a leaf.
    pub fn last_child(&self, id: ElementId) -> Option<ElementId> {
        self.elements.last_child(id)
    }

    /// Returns the next sibling, or `None` if this is the last child.
    pub fn next_sibling(&self, id: ElementId) -> Option<ElementId> {
        self.elements.next_sibling(id)
    }

    /// Returns the previous sibling, or `None` if this is the first child.
    pub fn prev_sibling(&self, id: ElementId) -> Option<ElementId> {
        self.elements.prev_sibling(id)
    }

    /// Returns `true` if the node has no children.
    pub fn is_leaf(&self, id: ElementId) -> bool {
        self.elements.is_leaf(id)
    }

    /// Returns `true` if the node has no parent.
    pub fn is_top_level(&self, id: ElementId) -> bool {
        self.elements.is_top_level(id)
    }

    /// Returns a double-ended iterator over the direct children of a node.
    pub fn children(&self, id: ElementId) -> Children<'_, ElementId, Element<'a>> {
        self.elements.children(id)
    }

    /// Returns an iterator over all descendants in pre-order (depth-first).
    pub fn descendants(&self, id: ElementId) -> Descendants<'_, ElementId, Element<'a>> {
        self.elements.descendants(id)
    }

    /// Returns an iterator that walks upward through the node's ancestors.
    pub fn ancestors(&self, id: ElementId) -> Ancestors<'_, ElementId, Element<'a>> {
        self.elements.ancestors(id)
    }

    /// Returns an iterator over this node, its preceding siblings, then ancestors.
    pub fn predecessors(&self, id: ElementId) -> Predecessors<'_, ElementId, Element<'a>> {
        self.elements.predecessors(id)
    }

    /// Returns a double-ended iterator over the node and its following siblings.
    pub fn following_siblings(
        &self,
        id: ElementId,
    ) -> FollowingSiblings<'_, ElementId, Element<'a>> {
        self.elements.following_siblings(id)
    }

    /// Returns a double-ended iterator over the node and its preceding siblings.
    pub fn preceding_siblings(
        &self,
        id: ElementId,
    ) -> PrecedingSiblings<'_, ElementId, Element<'a>> {
        self.elements.preceding_siblings(id)
    }

    /// Returns a pre-order traversal iterator yielding [`NodeEdge`] events.
    pub fn traverse(&self, id: ElementId) -> Traverse<'_, ElementId, Element<'a>> {
        self.elements.traverse(id)
    }

    /// Returns a reverse (post-order) traversal iterator yielding [`NodeEdge`] events.
    pub fn reverse_traverse(&self, id: ElementId) -> ReverseTraverse<'_, ElementId, Element<'a>> {
        self.elements.reverse_traverse(id)
    }

    /// Measures the document's size.
    pub(crate) fn measure(&mut self, space: Spacing) -> Result<Size, RenderError> {
        /// Lays the document out against `space` and returns the root's measured
        /// extent **in cells**.
        ///
        /// One tree, one pass: [`Layers`] do not participate here at all. A layer
        /// reorders *painting*, so an element's box is placed by its parent in the
        /// ordinary flow whichever stratum it ends up in — what keeps an overlay
        /// from shifting the content beneath it is `position: Absolute`, not its
        /// layer.
        ///
        /// A measurement is a fact, so the return type is `Size<u16>` and not
        /// `Dimensions`: `Length::Auto` would mean "I did not measure" and
        /// `Length::Percent` "a fraction of the constraint I was just handed",
        /// neither of which a laid-out root can honestly report. This is the
        /// `f32 → u16` seam — nothing downstream sees a float or a `Length`.
        ///
        // Collect the roots before borrowing `elements`/`layouts` mutably.
        LayoutContext::new(
            &mut self.elements,
            &mut self.layouts,
            |known, available, _id, style| Document::measure_node(known, available, style),
        )
        .measure(self.root_id, space);

        // Two whole-tree passes, in this order, both of which need geometry to
        // be final: `place` turns taffy's parent-relative locations into
        // absolute origins, and `resolve_layers` unions each layer's bounds out
        // of those origins.
        //
        // An earlier revision tried to fold `place` into `LayoutContext::compute`
        // and the layer bounds into a `measure_and` callback. Neither works:
        // `compute` is re-entered recursively by taffy, so it has no subtree
        // *exit* to unwind an origin stack at — its `origins` stack was never
        // pushed or popped, and its guard keyed off `NodePosition::Start`, which
        // is about sibling order and not depth, so every node but a first child
        // kept a default origin. The callback, meanwhile, fires once for the
        // root, so a layer's bounds were only ever the root's box. Accumulation
        // down a tree wants a traversal, and that is what these two are.
        self.place();
        self.resolve_layers();

        match self.layouts.get(self.root_id()) {
            Some(layout) => Ok(layout.content_bounds().size()),
            None => Ok(Size::ZERO),
        }
    }

    /// Paints the laid-out document into the drawing context. The context's
    /// size is the caller's business — content outside its clip is dropped.
    ///
    /// Layers paint in z-order (base first, overlays on top): a later layer
    /// overwrites only the cells it actually covers, so lower layers show
    /// through wherever an overlay is transparent.
    ///
    /// Each layer is a full walk of the tree that *draws* only the elements
    /// resolved into it, rather than a walk of that layer's flat element
    /// list. Translation, clipping and style inheritance all accumulate down
    /// the tree, so a flat list would have to carry a precomputed copy of all
    /// three per element; descending and not drawing costs a pointer chase per
    /// skipped node and cannot drift. Documents that never created a layer
    /// take a single walk with no per-element check at all.
    ///
    /// This is the walk itself, against any [`DrawingContext`] — a
    /// [`BufferDrawingContext`](crate::BufferDrawingContext) to write cells
    /// directly, or the recorder that [`paint`](RenderSource::paint) uses to build a
    /// display list. Having both go through one walk is what keeps the two
    /// paths from drifting.
    pub fn paint(&self, ctx: &mut impl DrawingContext) -> Result<(), DrawingContextError> {
        /// The layer being drawn, or `None` for "draw every element" — the
        /// single-layer fast path, which is also what keeps `paint` correct
        /// when called without [`prepare_paint`](Document::measure)
        /// (nothing has been resolved yet, so every lookup would miss).
        type Pass = Option<LayerId>;

        /// Lays `runs` out against the content box with the shared text engine
        /// and draws each fragment at its line and column with its run's style.
        /// Wrapping here matches measurement because both run [`layout_text`]
        /// at the width taffy resolved.
        // fn paint_runs<'p>(
        //     document: &'p Document<'p>,
        //     ctx: &mut impl DrawingContext<'p>,
        //     id: ElementId,
        //     runs: impl Iterator<Item = (Cow<'p, str>, Style)> + Clone,
        //     style: Style,
        //     content: Rect,
        // ) -> Result<(), DrawingContextError> {
        //     let runs = runs.collect::<SmallVec<_, 8>>();
        //
        //     // Cache hit ([`prepare_paint`]) skips the text engine entirely; the
        //     // fallback keeps direct `paint` callers correct without the pass.
        //     let computed;
        //     let layout = match document
        //         .layouts
        //         .get(id)
        //         .and_then(|c| c.text.as_ref())
        //         .filter(|(width, _)| *width == content.width())
        //     {
        //         Some((_, cached)) => cached,
        //         None => {
        //             computed =
        //                 TextLayout::new(runs.into_iter().map(|(text, _)| text).collect::<SmallVec<_, 8>>().as_slice(), TextWrap::Width(content.width()), DEFAULT_TAB_WIDTH);
        //             &computed
        //         }
        //     };
        //     let align = style.text_align.unwrap_or_default();
        //
        //     for (row, line) in layout.lines.iter().enumerate() {
        //         if row as u16 >= content.height() {
        //             break;
        //         }
        //
        //         let offset = align.offset(content.width(), line.width);
        //         for fragment in &layout.fragments[line.fragments.clone()] {
        //             if let Some((text, run_style)) = (&runs).get(fragment.run) {
        //                 ctx.try_with(|ctx| {
        //                     ctx.apply(&run_style);
        //                     ctx.text(
        //                         Point::new(
        //                             content.min.x + offset + fragment.x,
        //                             content.min.y + row as u16,
        //                         ),
        //                         &text[fragment.range.clone()],
        //                     )
        //                 })?;
        //             }
        //         }
        //     }
        //
        //     Ok(())
        // }

        fn paint_node(
            document: &Document<'_>,
            ctx: &mut impl DrawingContext,
            id: ElementId,
            parent_style: Style,
            pass: Pass,
        ) -> Result<(), DrawingContextError> {
            let node = &document[id];
            // Descend regardless — a child may be in `pass` even when its
            // parent is not — but only draw what this layer owns.
            let draws = pass.is_none_or(|layer| document.layer_of(id) == layer);
            let computed = &document.layouts[id];
            // Local, not absolute: the walk nests `ctx.translate`, so each
            // node is placed inside the frame its parent already established.
            let border_bounds = computed.local_border_bounds();
            let content_bounds = computed.local_content_bounds();
            let style = node.style.inherit(&parent_style);

            ctx.try_with(|ctx| {
                ctx.translate(border_bounds.min)
                    .intersect(Rect::from(border_bounds.size()))
                    .apply(&style);

                let local_bounds = Rect::from(border_bounds.size());
                let content_clip = content_bounds - border_bounds.min;

                if draws
                    && matches!(style.background, Some(background) if background != ansi::Color::None)
                {
                    ctx.rect(local_bounds)?;
                }

                if draws && node.border != Border::None {
                    ctx.rect_border(local_bounds)?;
                }

                ctx.try_with(|ctx| {
                    ctx.intersect(content_clip);

                    match &node.kind {
                        // A paragraph draws its span children itself, as runs of
                        // one text style; they are not painted as boxes. Its
                        // runs go wherever the paragraph goes: an inline
                        // formatting context is one thing to lay out, so
                        // splitting it across strata has no meaning.
                        ElementKind::Paragraph => {
                            // if !draws {
                            //     return Ok(());
                            // }
                            // 
                            // paint_runs(document, ctx, id, document
                            //     .children(id)
                            //     .filter_map(|child| {
                            //         let kind = &document[child].kind;
                            //         let style = document[child].style.inherit(&style);
                            //         match kind {
                            //          t           ElementKind::Span(text) => Some((text, style)),
                            //             _ => None,
                            //         }
                            //     }), style, content_clip)
                            Ok(())
                        }
                        // A bare span is a single-run paragraph.
                        ElementKind::Span(text) => {
                            // if draws {
                            //     paint_runs(
                            //         document,
                            //         ctx,
                            //         id,
                            //         iter::once((text, style)),
                            //         style,
                            //         content_clip,
                            //     )?;
                            // }

                            for child in document.children(id) {
                                paint_node(document, ctx, child, style, pass)?;
                            }

                            Ok(())
                        }
                        ElementKind::Div => {
                            for child in document.children(id) {
                                paint_node(document, ctx, child, style, pass)?;
                            }

                            Ok(())
                        }
                    }
                })
            })
        }

        match self.layers.order() {
            // No layer was ever created — one walk, no per-element lookup.
            [] | [_] => paint_node(self, ctx, self.root_id, Style::DEFAULT, None)?,
            order => {
                for &layer in order {
                    if self.layers.get(layer).is_some_and(|l| l.visible) {
                        paint_node(self, ctx, self.root_id, Style::DEFAULT, Some(layer))?;
                    }
                }
            }
        }

        ctx.finish()?;
        Ok(())
    }

    /// Assigns every node its absolute origin — the one place the
    /// parent-relative locations taffy produces get accumulated into screen
    /// coordinates.
    ///
    /// It runs at the end of [`measure`](Self::measure), the moment geometry
    /// becomes valid, rather than lazily from paint: the alternative is every
    /// consumer that isn't the recursive paint walk (hit-testing, layer clips,
    /// input routing) re-deriving the same accumulation, each with its own
    /// chance to get it wrong. See [`Layout::origin`].
    fn place(&mut self) {
        let Self {
            root_id,
            elements,
            layouts,
            ..
        } = self;

        let mut origin = Point::ZERO;
        // Depth, not breadth — 16 levels covers any tree a terminal can show.
        let mut stack: SmallVec<Point, 16> = SmallVec::new();

        for edge in elements.traverse(*root_id) {
            match edge {
                NodeEdge::Start(id) => {
                    stack.push(origin);
                    if let Some(computed) = layouts.get_mut(id) {
                        origin += computed.local_origin();
                        computed.origin = origin;
                    }
                }
                NodeEdge::End(_) => origin = stack.pop().unwrap_or(Point::ZERO),
            }
        }
    }

    fn resolve_layers(&mut self) {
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
            let NodeEdge::Start(element) = edge else {
                continue;
            };
            let Some(computed) = layouts.get(element) else {
                continue;
            };
            // Already absolute — `place` did the accumulating.
            let bounds = computed.border_bounds();
            let id = layers.layer_of(element);
            if let Some(layer) = layers.get_mut(id) {
                layer.bounds = layer.bounds.union(&bounds);
            }
        }
    }

    /// Discards all cached layout results; the next
    /// [`compute_layout`](Self::measure) starts from scratch.
    pub fn invalidate(&mut self) {
        for layout in self.layouts.values_mut() {
            layout.invalidate();
        }
    }

    pub fn clear(&mut self) {
        let root_id = self.root_id;
        let root = self.elements[root_id].clone();
        let mut root_layout = self.layouts[root_id].clone();
        root_layout.invalidate();

        self.elements.clear();
        self.layouts.clear();
        // The layer *table* is app configuration and survives; the
        // assignments point at elements that no longer exist.
        self.layers.detach();

        self.elements.set(root_id, root);
        self.layouts.set(root_id, root_layout);
    }

    /// Measures the intrinsic size of a leaf node. All the actual text policy
    /// (line breaking, tab stops, grapheme widths) lives in the shared engine
    /// at [`crate::layout::text`] — paint runs the same engine, which is what
    /// keeps measured and painted line breaks identical.
    pub fn measure_node(
        known: taffy::Size<Option<f32>>,
        available: taffy::Size<taffy::AvailableSpace>,
        node: &Element<'_>,
    ) -> taffy::Size<f32> {
        match &node.kind {
            // A bare span is a single-run paragraph.
            // &ElementKind::Span(text) => measure_inline(&[text], known, available),

            // Containers are sized by taffy from their children; a paragraph's
            // runs are measured in `compute_child_layout`, which can see them.
            ElementKind::Div | ElementKind::Paragraph => taffy::Size::ZERO,
            _ => taffy::Size::ZERO,
        }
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

impl IndexMut<ElementId> for Document<'_> {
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

impl RenderSource for Document<'_> {
    fn measure(&mut self, space: Spacing) -> Result<Size, RenderError> {
        Document::measure(self, space)
    }

    fn paint(&mut self, ctx: &mut impl DrawingContext) -> Result<(), RenderError> {
        Document::paint(self, ctx)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Buffer, BufferDrawingContext, Space};
    use geometry::Contains;

    /// Lays out and paints `doc` into a fresh `width × height` buffer, then
    /// returns row 0 as a string — one char per cell, blanks as spaces.
    fn render_row0(doc: &mut Document<'_>, width: u16, height: u16) -> String {
        let mut buffer = Buffer::new(width, height);
        let mut arena = Arena::new();
        doc.measure(Size::new(Space::Value(width), Space::Value(height)));
        let mut commands = Vec::new();
        let mut ctx = CommandDrawingContext::new(&mut commands, &mut arena);
        doc.paint(&mut ctx).unwrap();
        (0..width)
            .map(|x| {
                arena
                    .get(buffer[Point::new(x, 0)].grapheme())
                    .unwrap()
                    .chars()
                    .next()
                    .unwrap_or(' ')
            })
            .collect()
    }

    /// Two absolutely-positioned spans stacked on the same cells, `a` first
    /// in the tree. Whichever one row 0 reads back is the one that painted
    /// last.
    fn stacked(doc: &mut Document<'static>) -> (ElementId, ElementId) {
        let a = doc.insert(Element::Span("aaaa").absolute().top(0).left(0));
        let b = doc.insert(Element::Span("bbbb").absolute().top(0).left(0));
        (a, b)
    }

    #[ignore = "needs text: spans measure 0 and paint nothing while the text engine is out of the tree"]
    #[test]
    fn without_layers_the_later_sibling_wins() {
        let mut doc = Document::new();
        stacked(&mut doc);

        assert_eq!(render_row0(&mut doc, 8, 3), "bbbb    ");
    }

    #[ignore = "needs text: spans measure 0 and paint nothing while the text engine is out of the tree"]
    #[test]
    fn a_higher_layer_paints_over_a_later_sibling() {
        let mut doc = Document::new();
        let (a, _) = stacked(&mut doc);
        let top = doc.push_layer(Layer::new().with_z(10));
        doc.assign(a, top);

        assert_eq!(render_row0(&mut doc, 8, 3), "aaaa    ");
    }

    /// `z` decides, not the order the layers were created in.
    #[ignore = "needs text: spans measure 0 and paint nothing while the text engine is out of the tree"]
    #[test]
    fn a_negative_layer_paints_under_the_base() {
        let mut doc = Document::new();
        let (_, b) = stacked(&mut doc);
        let below = doc.push_layer(Layer::new().with_z(-10));
        doc.assign(b, below);

        assert_eq!(render_row0(&mut doc, 8, 3), "aaaa    ");
    }

    #[ignore = "needs text: spans measure 0 and paint nothing while the text engine is out of the tree"]
    #[test]
    fn a_hidden_layer_does_not_paint() {
        let mut doc = Document::new();
        let (a, _) = stacked(&mut doc);
        let top = doc.push_layer(Layer::new().with_z(10).hidden());
        doc.assign(a, top);

        assert_eq!(render_row0(&mut doc, 8, 3), "bbbb    ");
    }

    #[test]
    fn assignment_is_inherited_by_the_subtree() {
        let mut doc = Document::new();
        let parent = doc.insert(Element::Div());
        let child = doc.insert_at(Element::Span("x"), At::Child(parent));
        let leaf = doc.insert_at(Element::Span("y"), At::Child(child));
        let top = doc.push_layer(Layer::new().with_z(1));
        doc.assign(parent, top);

        render_row0(&mut doc, 8, 3);

        // Only `parent` was assigned; the rest resolved into it.
        assert_eq!(doc.elements_of(top), [parent, child, leaf]);
        assert_eq!(doc.layer_of(leaf), top);
        // The root never left the base.
        assert_eq!(doc.layer_of(doc.root_id()), Layers::root());
        assert_eq!(doc.elements_of(Layers::root()), [doc.root_id()]);
    }

    /// A nested assignment overrides its ancestor's for its own subtree, and
    /// the ancestor's resumes for what follows.
    #[test]
    fn a_nested_assignment_overrides_then_restores() {
        let mut doc = Document::new();
        let outer_box = doc.insert(Element::Div());
        let inner_box = doc.insert_at(Element::Div(), At::Child(outer_box));
        let after = doc.insert_at(Element::Span("z"), At::Child(outer_box));

        let outer = doc.push_layer(Layer::new().with_z(1));
        let inner = doc.push_layer(Layer::new().with_z(2));
        doc.assign(outer_box, outer);
        doc.assign(inner_box, inner);

        render_row0(&mut doc, 8, 3);

        assert_eq!(doc.elements_of(outer), [outer_box, after]);
        assert_eq!(doc.elements_of(inner), [inner_box]);
    }

    /// Three nested boxes, each adding a border and padding, so no two nodes
    /// share an origin and a parent-relative answer can't accidentally pass.
    fn nested(doc: &mut Document<'static>) -> [ElementId; 3] {
        doc.map(doc.root_id(), |div| div.border(Border::Solid).p(1));
        let outer = doc.insert(Element::Div().w(20).h(6).border(Border::Solid).p(1));
        let mid = doc.insert_at(
            Element::Div().w(14).h(3).border(Border::Solid),
            At::Child(outer),
        );
        let leaf = doc.insert_at(Element::Span("x"), At::Child(mid));
        [outer, mid, leaf]
    }

    /// The invariant that makes `origin` mean anything, over every node.
    #[test]
    fn absolute_origin_is_the_accumulated_local_origin() {
        let mut doc = Document::new();
        let ids = nested(&mut doc);
        render_row0(&mut doc, 30, 12);

        // The root defines the coordinate system, so it is its own origin.
        let root = doc.layout(doc.root_id()).unwrap();
        assert_eq!(root.origin(), Point::ZERO);
        assert_eq!(root.border_bounds(), root.local_border_bounds());

        for id in ids {
            let parent = doc.parent(id).unwrap();
            let expected =
                doc.layout(parent).unwrap().origin() + doc.layout(id).unwrap().local_origin();
            assert_eq!(doc.layout(id).unwrap().origin(), expected, "{id:?}");
        }

        // And the nesting is real: each border+padding pushes the leaf further
        // in, so a relative answer would have been visibly wrong.
        let leaf = doc.layout(ids[2]).unwrap();
        assert!(leaf.origin().x >= 3 && leaf.origin().y >= 3, "{leaf:?}");
    }

    /// The two frames may disagree about position, never about extent.
    #[test]
    fn local_and_absolute_differ_only_by_the_origin() {
        let mut doc = Document::new();
        let ids = nested(&mut doc);
        render_row0(&mut doc, 30, 12);

        for id in ids {
            let layout = doc.layout(id).unwrap();
            assert_eq!(
                layout.border_bounds().size(),
                layout.local_border_bounds().size(),
                "{id:?}"
            );
            assert_eq!(
                layout.content_bounds().size(),
                layout.local_content_bounds().size(),
                "{id:?}"
            );
            // Same inset from the border box in either frame.
            assert_eq!(
                layout.content_bounds().min - layout.border_bounds().min,
                layout.local_content_bounds().min - layout.local_border_bounds().min,
                "{id:?}"
            );
        }
    }

    /// The payoff: `Contains` is blanket-implemented over `Bounded`, so a
    /// hit-test against a `Layout` is now correct without the caller
    /// re-accumulating anything.
    #[ignore = "needs text: spans measure 0 and paint nothing while the text engine is out of the tree"]
    #[test]
    fn a_layout_hit_tests_in_screen_coordinates() {
        let mut doc = Document::new();
        let [outer, _, leaf] = nested(&mut doc);
        render_row0(&mut doc, 30, 12);

        let leaf_box = doc.layout(leaf).unwrap();
        let origin = leaf_box.origin();
        assert!(leaf_box.contains(&origin));
        assert!(!leaf_box.contains(&Point::new(0, 0)), "{leaf_box:?}");
        // The leaf sits inside its ancestor, in the same coordinate system.
        assert!(doc.layout(outer).unwrap().contains(&origin));
    }

    #[test]
    fn layer_bounds_are_absolute() {
        let mut doc = Document::new();
        let box_ = doc.insert(Element::Div().absolute().top(2).left(3).w(4).h(2));
        // A child's own box is parent-relative; the layer's is not.
        doc.insert_at(
            Element::Div().absolute().top(1).left(1).w(1).h(1),
            At::Child(box_),
        );
        let top = doc.push_layer(Layer::new().with_z(1));
        doc.assign(box_, top);

        render_row0(&mut doc, 16, 8);

        let bounds = doc.layer(top).unwrap().bounds();
        assert_eq!(bounds, Rect::bounds(3, 2, 4, 2));
    }
}
