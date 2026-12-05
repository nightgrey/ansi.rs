use crate::LayoutStyled;
use crate::layout_style::{Display, LayoutStyle};
use derive_more::{Deref, DerefMut};
use std::borrow::Cow;
use tree::id;

/// What an [`Element`] is, not how it looks.
#[derive(Clone, Debug)]
pub enum ElementKind<'a> {
    /// A run of inline text.
    Span(Cow<'a, str>),
    /// A block that flows its span children as one text.
    Paragraph,
    /// A plain block: children lay out in a column.
    Div,
}

id!(ElementId);

/// A node in the document tree: a [`kind`](Self::kind) plus its own
/// [`style`](Self::style), which children inherit from.
#[derive(Clone, Debug, Deref, DerefMut)]
pub struct Element<'a> {
    /// What the element is.
    pub kind: ElementKind<'a>,
    /// The element's own style.
    #[deref]
    #[deref_mut]
    pub style: LayoutStyle,
}

impl<'a> Element<'a> {
    /// A block-level element that lays its direct [`ElementKind::Span`]
    /// children out as one flowing text: runs concatenate in tree order,
    /// wrap at UAX #14 break opportunities, and align per
    /// [`text_align`](crate::LayoutStyled::text_align).
    ///
    /// This is the only element that establishes an inline formatting
    /// context — spans elsewhere are independent boxes, and non-span
    /// children of a paragraph are skipped.
    #[must_use]
    pub fn paragraph() -> Self {
        Self {
            kind: ElementKind::Paragraph,
            style: LayoutStyle {
                display: Display::Block,
                ..Default::default()
            },
        }
    }

    /// A plain block: children lay out in a column.
    #[must_use]
    pub fn div() -> Self {
        Self {
            kind: ElementKind::Div,
            style: LayoutStyle {
                display: Display::Block,
                ..Default::default()
            },
        }
    }

    /// A run of inline text, styled and positioned by its parent's inline
    /// formatting context.
    #[must_use]
    pub fn span(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            kind: ElementKind::Span(text.into()),
            style: LayoutStyle {
                display: Display::Inline,
                ..Default::default()
            },
        }
    }

    /// Change the text of a span; on any other element kind this is a
    /// no-op.
    #[must_use]
    pub fn text(mut self, text: impl Into<Cow<'a, str>>) -> Self {
        self.kind = match self.kind {
            ElementKind::Span(_) => ElementKind::Span(text.into()),
            k => k,
        };
        self
    }
}

impl LayoutStyled for Element<'_> {
    fn style(&self) -> &LayoutStyle {
        &self.style
    }
    fn style_mut(&mut self) -> &mut LayoutStyle {
        &mut self.style
    }
}

impl LayoutStyled for &mut Element<'_> {
    fn style(&self) -> &LayoutStyle {
        &self.style
    }
    fn style_mut(&mut self) -> &mut LayoutStyle {
        &mut self.style
    }
}
