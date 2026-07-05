use crate::drawing::*;
use crate::layout::*;
use geometry::{Bounded, Rect};
use std::ops::{Index, IndexMut};
use tree::{At, Secondary, Tree};

#[derive(Debug, Clone)]
pub struct Document<'a> {
    root_id: ElementId,
    elements: Tree<ElementId, Element<'a>>,
    layouts: Secondary<ElementId, Computed>,
}

impl<'a> Document<'a> {
    pub fn new() -> Self {
        let mut elements = Tree::default();
        let mut layouts = Secondary::default();

        let root_id = elements.insert(Element::Div().size(Length::MAX, Length::MAX));
        layouts.insert(root_id, Computed::default());

        Self {
            root_id,
            elements,
            layouts,
        }
    }

    pub fn root(&self) -> &Element<'a> {
        &self.elements[self.root_id]
    }

    pub fn root_mut(&mut self) -> &mut Element<'a> {
        &mut self.elements[self.root_id]
    }

    /// Sets the root node.
    pub fn set_root(&mut self, node: Element<'a>) {
        self.set(self.root_id, node);
    }

    /// Applies a function to the root element.
    pub fn map_root(&mut self, f: impl FnOnce(Element<'a>) -> Element<'a>) -> &mut Element<'a> {
        let root = self.root_mut();
        *root = f(root.clone());
        self.mark_dirty(self.root_id);
        self.root_mut()
    }

    pub fn root_id(&self) -> ElementId {
        self.root_id
    }

    pub fn element(&self, id: ElementId) -> Option<&Element<'a>> {
        self.elements.get(id)
    }

    pub fn element_mut(&mut self, id: ElementId) -> Option<&mut Element<'a>> {
        self.elements.get_mut(id)
    }

    pub fn computed(&self, id: ElementId) -> Option<&Computed> {
        self.layouts.get(id)
    }

    pub fn computed_mut(&mut self, id: ElementId) -> Option<&mut Computed> {
        self.layouts.get_mut(id)
    }

    /// Sets the node at the given id.
    pub fn set(&mut self, id: ElementId, node: Element<'a>) {
        self.elements.set(id, node);
        self.mark_dirty(id);
    }

    /// Applies a function to the element with the given id.
    pub fn map(
        &mut self,
        id: ElementId,
        f: impl FnOnce(Element<'a>) -> Element<'a>,
    ) -> Option<&mut Element<'a>> {
        let element = self.element_mut(id)?;
        *element = f(element.clone());
        self.mark_dirty(id);
        self.element_mut(id)
    }

    /// Inserts a node as the last child of the root.
    pub fn insert(&mut self, node: Element<'a>) -> ElementId {
        self.insert_at(node, At::Child(self.root_id))
    }

    /// Inserts a node at the given position.
    pub fn insert_at(&mut self, node: Element<'a>, at: At<ElementId>) -> ElementId {
        let id = self.elements.insert_at(node, at);
        self.layouts.insert(id, Computed::default());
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
                computed.mark(Dirty::All);
            }
            next = self.elements.parent(id);
        }
    }

    pub fn children(&self, id: ElementId) -> impl Iterator<Item = ElementId> + '_ {
        self.elements.children(id)
    }

    pub fn mark_computed(&mut self, id: ElementId, flags: Dirty) {
        if let Some(c) = self.computed_mut(id) {
            c.mark(flags)
        }
    }

    pub fn unmark_computed(&mut self, id: ElementId, flags: Dirty) {
        if let Some(c) = self.computed_mut(id) {
            c.unmark(flags)
        }
    }

    pub fn compute_layout(&mut self, space: impl Into<Space>) {
        let mut context = LayoutContext::new(
            &mut self.elements,
            &mut self.layouts,
            |known, available, _id, style| measure(known, available, style),
        );

        context.compute_layout(self.root_id, space.into());
    }

    /// Paints the laid-out document into the drawing context. The context's
    /// size is the caller's business — content outside its clip is dropped.
    pub fn paint<C: DrawingContext>(&self, ctx: &mut C) -> Result<(), C::Error> {
        self.paint_node(ctx, self.root_id, Layout::DEFAULT)?;
        ctx.finish()?;
        Ok(())
    }

    /// Discards all cached layout results; the next
    /// [`compute_layout`](Self::compute_layout) starts from scratch.
    pub fn invalidate(&mut self) {
        for id in self.elements.keys() {
            let computed = &mut self.layouts[id];
            computed.cache.clear();
            computed.mark(Dirty::All);
        }
    }

    pub fn clear(&mut self) {
        self.elements.clear();
        self.layouts.clear();

        self.root_id = self.elements.insert(Element::Div());
        self.layouts.insert(self.root_id, Computed::default());
    }

    fn paint_node<C: DrawingContext>(
        &self,
        ctx: &mut C,
        id: ElementId,
        parent_layout: Layout,
    ) -> Result<(), C::Error> {
        let node = &self[id];
        let computed = &self.layouts[id];
        let border_bounds = computed.border_bounds();
        let content_bounds = computed.content_bounds();
        let style = node.layout.inherit(parent_layout);

        ctx.try_with(|ctx| {
            ctx.translate(border_bounds.min)
                .clip(Rect::from(border_bounds.size()))
                .style(style)
                .border_style(node.border);

            let local_bounds = Rect::from(border_bounds.size());
            let content_clip = content_bounds - border_bounds.min;

            if matches!(style.background, Some(background) if background != ansi::Color::None) {
                ctx.rect(local_bounds)?;
            }

            if node.border != Border::None {
                ctx.border(local_bounds)?;
            }

            if let ElementKind::Span(text) = &node.kind {
                ctx.text(content_clip.min, text)?;
            }

            ctx.try_with(|ctx| {
                ctx.clip(content_clip);

                for child in self.children(id) {
                    self.paint_node(ctx, child, style)?;
                }

                Ok(())
            })
        })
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
