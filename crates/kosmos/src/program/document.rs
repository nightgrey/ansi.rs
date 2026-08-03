use crate::layout::{DEFAULT_TAB_WIDTH, TextLayout, TextWrap};
use crate::{Border, Dirty, DrawingContext, Element, ElementId, ElementKind, Style, Layout, LayoutContext, Styled, Dimension, MeasureFunction, from_tree, Space, Sizing, };
use crate::{DrawingContextExt, measure_inline};
use geometry::{Bounded, Point, Rect, Size};
use number::{Max, Zero};
use smallvec::SmallVec;
use std::ops::{Index, IndexMut};
use tree::{
    Ancestors, At, Children, Descendants, FollowingSiblings, PrecedingSiblings, Predecessors,
    ReverseTraverse, Secondary, Traverse, Tree,
};
#[derive(Debug, Clone)]
pub struct Document<'a> {
    root_id: ElementId,
    pub(crate) elements: Tree<ElementId, Element<'a>>,
    pub(crate) layouts: Secondary<ElementId, Layout>,
}

impl<'a> Document<'a> {
    #[must_use]
    pub fn new() -> Self {
        let mut elements = Tree::default();
        let mut layouts = Secondary::default();

        let root_id = elements.insert(Element::Div().size(Dimension::MAX, Dimension::MAX));
        layouts.insert(root_id, Layout::default());

        Self {
            root_id: root_id,
            elements,
            layouts,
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
    #[must_use]
    pub fn get(&self, id: ElementId) -> Option<&Element<'a>> {
        self.elements.get(id)
    }

    pub fn get_mut(&mut self, id: ElementId) -> Option<&mut Element<'a>> {
        self.elements.get_mut(id)
    }

    pub fn root(&self) -> &Element<'a> {
        &self.elements[self.root_id]
    }

    pub fn root_mut(&mut self) -> &mut Element<'a> {
        &mut self.elements[self.root_id]
    }

    pub fn layout(&self, id: ElementId) -> Option<&Layout> {
        self.layouts.get(id)
    }

    pub fn layout_mut(&mut self, id: ElementId) -> Option<&mut Layout> {
        self.layouts.get_mut(id)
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
        self.elements.get_mut(id).map(|node| {
            node.style = f(node.style);
            &mut node.style
        })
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
                computed.text = None;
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

    /// Lays every layer out against the same `space`. Overlays lay out
    /// independently of the base — an overlay never shifts base content —
    /// but share the viewport constraint, so they cover the same coordinate
    /// system the base does.
    /// Returns the root's measured extent **in cells**.
    ///
    /// A measurement is a fact, so the return type is `Size<u16>` and not
    /// `Dimensions`: `Length::Auto` would mean "I did not measure" and
    /// `Length::Percent` "a fraction of the constraint I was just handed",
    /// neither of which a laid-out root can honestly report. This is the
    /// `f32 → u16` seam — nothing downstream sees a float or a `Length`.
    pub fn measure(&mut self, space: Sizing<Space>) -> Size {
        // Collect the roots before borrowing `elements`/`layouts` mutably.
        let mut context = LayoutContext::new(
            &mut self.elements,
            &mut self.layouts,
            |known, available, _id, style| Document::measure_node(known, available, style),
        );

        context.compute_layout(self.root_id, space);

        // No computed root means nothing was laid out. Zero is the honest
        // answer; inventing the constraint back would report the *offer* as
        // if the content had asked for it.
        self.layout(self.root_id())
            .map_or(geometry::Size::ZERO, |layout| {
                let content = layout.content_bounds();
                geometry::Size::new(content.width(), content.height())
            })
    }

    /// Fills the paint-side text-layout cache: every span/paragraph whose
    /// cache is missing (content changed) or was computed at a different
    /// content width (relayout) runs the shared text engine once at its
    /// final width. [`paint`](Self::paint) then reads the cache instead of
    /// re-running the engine per node per frame; calling `paint` without
    /// this pass stays correct (it computes uncached).
    pub fn prepare_paint(&mut self) {
        for id in self.elements.keys() {
            let Some(computed) = self.layouts.get(id) else {
                continue;
            };
            let width = computed.content_bounds().width();
            if matches!(computed.text, Some((w, _)) if w == width) {
                continue;
            }


        }
    }

    /// Paints the laid-out document into the drawing context. The context's
    /// size is the caller's business — content outside its clip is dropped.
    ///
    /// Layers paint in z-order (base first, overlays on top): a later layer
    /// overwrites only the cells it actually covers, so lower layers show
    /// through wherever an overlay is transparent.
    pub fn paint<C: DrawingContext>(&self, ctx: &mut C) -> Result<(), C::Error> {

        fn paint_node<C: DrawingContext>(
            doc: &Document<'_>,
            ctx: &mut C,
            id: ElementId,
            parent_style: Style,
        ) -> Result<(), C::Error> {
            let node = &doc[id];
            let computed = &doc.layouts[id];
            let border_bounds = computed.border_bounds();
            let content_bounds = computed.content_bounds();
            let style = node.style.inherit(parent_style);

            ctx.try_with(|ctx| {
                ctx.translate(border_bounds.min)
                    .intersect(Rect::from(border_bounds.size()))
                    .clone_from(&style);

                let local_bounds = Rect::from(border_bounds.size());
                let content_clip = content_bounds - border_bounds.min;

                if matches!(style.background, Some(background) if background != ansi::Color::None) {
                    ctx.rect(local_bounds)?;
                }

                if node.border != Border::None {
                    ctx.rect_border(local_bounds)?;
                }

                ctx.try_with(|ctx| {
                    ctx.intersect(content_clip);

                    match &node.kind {
                        // A paragraph draws its span children itself, as runs of
                        // one text style; they are not painted as boxes.
                        ElementKind::Paragraph => {
                            let runs: SmallVec<(&str, Style), 8> = doc
                                .children(id)
                                .filter_map(|child| match &doc[child].kind {
                                    ElementKind::Span(text) => {
                                        Some((text.as_ref(), doc[child].style.inherit(style)))
                                    }
                                    _ => None,
                                })
                                .collect();

                            doc.paint_runs(ctx, id, &runs, style, content_clip)
                        }
                        // A bare span is a single-run paragraph.
                        ElementKind::Span(text) => {
                            doc.paint_runs(ctx, id, &[(text.as_ref(), style)], style, content_clip)?;

                            for child in doc.children(id) {
                                paint_node(doc, ctx, child, style)?;
                            }

                            Ok(())
                        }
                        ElementKind::Div => {
                            for child in doc.children(id) {
                                paint_node(doc, ctx, child, style)?;
                            }

                            Ok(())
                        }
                    }
                })
            })
        }

        paint_node(self, ctx, self.root_id, Style::DEFAULT)?;
        ctx.finish()?;
        Ok(())
    }

    /// Discards all cached layout results; the next
    /// [`compute_layout`](Self::measure) starts from scratch.
    pub fn invalidate(&mut self) {
        for id in self.elements.keys() {
            let computed = &mut self.layouts[id];
            computed.cache.clear();
            computed.text = None;
            computed.mark(Dirty::All);
        }
    }

    pub fn clear(&mut self) {
        self.elements.clear();
        self.layouts.clear();

        self.root_id = self.elements.insert(Element::Div());
        self.layouts
            .insert(self.root_id, Layout::default());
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
            ElementKind::Span(text) => measure_inline(&[text.as_ref()], known, available),

            // Containers are sized by taffy from their children; a paragraph's
            // runs are measured in `compute_child_layout`, which can see them.
            ElementKind::Div | ElementKind::Paragraph => taffy::Size::ZERO,
        }
    }

    /// Lays `runs` out against the content box with the shared text engine
    /// and draws each fragment at its line and column with its run's style.
    /// Wrapping here matches measurement because both run [`layout_text`]
    /// at the width taffy resolved.
    fn paint_runs<C: DrawingContext>(
        &self,
        ctx: &mut C,
        id: ElementId,
        runs: &[(&str, Style)],
        style: Style,
        content: Rect,
    ) -> Result<(), C::Error> {
        // Cache hit ([`prepare_paint`]) skips the text engine entirely; the
        // fallback keeps direct `paint` callers correct without the pass.
        let computed;
        let layout = match self
            .layouts
            .get(id)
            .and_then(|c| c.text.as_ref())
            .filter(|(width, _)| *width == content.width())
        {
            Some((_, cached)) => cached,
            None => {
                let texts: SmallVec<&str, 8> = runs.iter().map(|(text, _)| *text).collect();
                computed =
                    TextLayout::new(&texts, TextWrap::Width(content.width()), DEFAULT_TAB_WIDTH);
                &computed
            }
        };
        let align = style.text_align.unwrap_or_default();

        for (row, line) in layout.lines.iter().enumerate() {
            if row as u16 >= content.height() {
                break;
            }

            let offset = align.offset(content.width(), line.width);

            for fragment in &layout.fragments[line.fragments.clone()] {
                let (text, run_style) = &runs[fragment.run];
                ctx.try_with(|ctx| {
                    ctx.clone_from(run_style);
                    ctx.line(
                        Point::new(
                            content.min.x + offset + fragment.x,
                            content.min.y + row as u16,
                        ),
                        &text[fragment.range.clone()],
                    )
                })?;
            }
        }

        Ok(())
    }
}

impl Default for Document<'_> {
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

pub struct DocumentNode<'a> {
    document: &'a mut Document<'a>,
    id: ElementId,
}

impl<'a> DocumentNode<'a> {
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// Returns the parent of the given node, or `None` if it is a root.
    pub fn parent(&self) -> Option<ElementId> {
        self.document.parent(self.id)
    }

    /// Returns the first child of the given node, or `None` if it is a leaf.
    pub fn first_child(&self) -> Option<ElementId> {
        self.document.first_child(self.id)
    }

    /// Returns the last child of the given node, or `None` if it is a leaf.
    pub fn last_child(&self) -> Option<ElementId> {
        self.document.last_child(self.id)
    }

    /// Returns the next sibling, or `None` if this is the last child.
    pub fn next_sibling(&self) -> Option<ElementId> {
        self.document.next_sibling(self.id)
    }

    /// Returns the previous sibling, or `None` if this is the first child.
    pub fn prev_sibling(&self) -> Option<ElementId> {
        self.document.prev_sibling(self.id)
    }

    /// Returns `true` if the node has no children.
    pub fn is_leaf(&self) -> bool {
        self.document.is_leaf(self.id)
    }

    /// Returns `true` if the node has no parent.
    pub fn is_top_level(&self) -> bool {
        self.document.is_top_level(self.id)
    }

    /// Returns a double-ended iterator over the direct children of a node.
    pub fn children(&self) -> Children<'_, ElementId, Element<'a>> {
        self.document.children(self.id)
    }

    /// Returns an iterator over all descendants in pre-order (depth-first).
    pub fn descendants(&self) -> Descendants<'_, ElementId, Element<'a>> {
        self.document.descendants(self.id)
    }

    /// Returns an iterator that walks upward through the node's ancestors.
    pub fn ancestors(&self) -> Ancestors<'_, ElementId, Element<'a>> {
        self.document.ancestors(self.id)
    }

    /// Returns an iterator over this node, its preceding siblings, then ancestors.
    pub fn predecessors(&self) -> Predecessors<'_, ElementId, Element<'a>> {
        self.document.predecessors(self.id)
    }

    /// Returns a double-ended iterator over the node and its following siblings.
    pub fn following_siblings(&self) -> FollowingSiblings<'_, ElementId, Element<'a>> {
        self.document.following_siblings(self.id)
    }

    /// Returns a double-ended iterator over the node and its preceding siblings.
    pub fn preceding_siblings(&self) -> PrecedingSiblings<'_, ElementId, Element<'a>> {
        self.document.preceding_siblings(self.id)
    }

    /// Returns a pre-order traversal iterator yielding [`NodeEdge`] events.
    pub fn traverse(&self) -> Traverse<'_, ElementId, Element<'a>> {
        self.document.traverse(self.id)
    }

    /// Returns a reverse (post-order) traversal iterator yielding [`NodeEdge`] events.
    pub fn reverse_traverse(&self) -> ReverseTraverse<'_, ElementId, Element<'a>> {
        self.document.reverse_traverse(self.id)
    }
}

impl<'a> AsRef<Element<'a>> for DocumentNode<'a> {
    fn as_ref(&self) -> &Element<'a> {
        &self.document[self.id]
    }
}

impl<'a> Styled for DocumentNode<'a> {
    fn style(&self) -> &Style {
        &self.document.elements[self.id].style
    }

    fn style_mut(&mut self) -> &mut Style {
        &mut self.document.elements[self.id].style
    }
}

impl<'a> Styled for &'a mut DocumentNode<'a> {
    fn style(&self) -> &Style {
        &self.document.elements[self.id].style
    }

    fn style_mut(&mut self) -> &mut Style {
        &mut self.document.elements[self.id].style
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Buffer, BufferDrawingContext, Graphemes};

    /// Lays out and paints `doc` into a fresh `width × height` buffer, then
    /// returns row 0 as a string — one char per cell, blanks as spaces.
    fn render_row0(doc: &mut Document<'_>, width: u16, height: u16) -> String {
        let mut buffer = Buffer::new(width, height);
        let mut arena = Graphemes::new();
        doc.measure(Sizing::new(Space::Value(width), Space::Value(height)));
        doc.prepare_paint();
        doc.paint(&mut BufferDrawingContext::new(&mut buffer, &mut arena))
            .unwrap();
        (0..width)
            .map(|x| {
                buffer[Point::new(x, 0)]
                    .grapheme()
                    .as_str(&arena)
                    .chars()
                    .next()
                    .unwrap_or(' ')
            })
            .collect()
    }

}
