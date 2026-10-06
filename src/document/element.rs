use crate::Stylize;
use crate::document::style::{Display, Style};
use derive_more::{Deref, DerefMut};
use std::borrow::Cow;
use tree::id;

#[derive(Clone, Debug)]
pub enum ElementKind<'a> {
    Span(Cow<'a, str>),
    Paragraph,
    Div,
}

id!(ElementId);

#[derive(Clone, Debug, Deref, DerefMut)]
pub struct Element<'a> {
    pub kind: ElementKind<'a>,
    #[deref]
    #[deref_mut]
    pub style: Style,
}

#[allow(non_snake_case)]
impl<'a> Element<'a> {
    /// A block-level element that lays its direct [`Span`](Self::Span)
    /// children out as one flowing text: runs concatenate in tree order,
    /// wrap at UAX #14 break opportunities, and align per
    /// [`text_align`](crate::Stylize::text_align).
    ///
    /// This is the only element that establishes an inline formatting
    /// context — spans elsewhere are independent boxes, and non-span
    /// children of a paragraph are skipped.
    #[must_use]
    pub fn paragraph() -> Self {
        Self {
            kind: ElementKind::Paragraph,
            style: Style {
                display: Display::Block,
                ..Default::default()
            },
        }
    }

    #[must_use]
    pub fn div() -> Self {
        Self {
            kind: ElementKind::Div,
            style: Style {
                display: Display::Block,
                ..Default::default()
            },
        }
    }

    pub fn span(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            kind: ElementKind::Span(text.into()),
            style: Style {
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

impl Stylize for Element<'_> {
    fn style(&self) -> &Style {
        &self.style
    }
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Stylize for &mut Element<'_> {
    fn style(&self) -> &Style {
        &self.style
    }
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}
