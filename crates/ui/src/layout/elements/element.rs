use crate::layout::Layouted;
use crate::layout::{Display, Layout};
use derive_more::{Deref, DerefMut};
use std::borrow::Cow;
use tree::id;

#[derive(Clone, Debug)]
pub enum ElementKind<'a> {
    Span(Cow<'a, str>),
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
    pub fn Span(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            kind: ElementKind::Span(text.into()),
            layout: Layout {
                display: Display::Inline,
                ..Default::default()
            },
        }
    }

    pub fn Div() -> Self {
        Self {
            kind: ElementKind::Div,
            layout: Layout {
                display: Display::Block,
                ..Default::default()
            },
        }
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
