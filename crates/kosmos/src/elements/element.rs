use crate::Layouted;
use crate::layout::{Display, Layout};
use derive_more::{Deref, DerefMut};
use std::borrow::Cow;
use tree::id;

#[derive(Clone, Debug)]
pub enum ElementKind<'a> {
    Span(Cow<'a, str>),
    Paragraph,
    Div,
}

id!(pub struct ElementId);

#[derive(Clone, Debug, Deref, DerefMut)]
pub struct Element<'a> {
    pub kind: ElementKind<'a>,
    #[deref]
    #[deref_mut]
    pub layout: Layout,
}

#[allow(non_snake_case)]
impl<'a> Element<'a> {
    /// A block-level element that lays its direct [`Span`](Self::Span)
    /// children out as one flowing text: runs concatenate in tree order,
    /// wrap at UAX #14 break opportunities, and align per
    /// [`text_align`](crate::Layouted::text_align).
    ///
    /// This is the only element that establishes an inline formatting
    /// context — spans elsewhere are independent boxes, and non-span
    /// children of a paragraph are skipped.
    #[must_use]
    pub fn Paragraph() -> Self {
        Self {
            kind: ElementKind::Paragraph,
            layout: Layout {
                display: Display::Block,
                ..Default::default()
            },
        }
    }

    #[must_use]
    pub fn Div() -> Self {
        Self {
            kind: ElementKind::Div,
            layout: Layout {
                display: Display::Block,
                ..Default::default()
            },
        }
    }

    pub fn Span(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            kind: ElementKind::Span(text.into()),
            layout: Layout {
                display: Display::Inline,
                ..Default::default()
            },
        }
    }
    
    pub fn text(mut self, text: impl Into<Cow<'a, str>>) -> Self {
        self.kind = match self.kind {
            ElementKind::Span(_) => ElementKind::Span(text.into()),
            k => k,
        };
        self
    }
}

impl Layouted for Element<'_> {
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn layout_mut(&mut self) -> &mut Layout {
        &mut self.layout
    }
}

impl Layouted for &mut Element<'_> {
    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn layout_mut(&mut self) -> &mut Layout {
        &mut self.layout
    }
}
