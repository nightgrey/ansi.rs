use std::borrow::Cow;
use std::fmt;
use std::fmt::{Display, Formatter};
use crate::{EventLike, WithMeta, Meta, WithButton, PointerEvent, PointerButton, PointerEventKind};
use geometry::Point;


#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollEventKind {
    #[default]
    Move,
    End,
}

const impl ScrollEventKind {
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            ScrollEventKind::Move => Cow::Borrowed("Move"),
            ScrollEventKind::End => Cow::Borrowed("End"),
        }
    }

    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            ScrollEventKind::Move => Some(Cow::Borrowed("↕  ")),
            ScrollEventKind::End => Some(Cow::Borrowed("CANCEL")),
        }
    }
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct ScrollEvent {
    pub button: ScrollButton,
    pub kind: ScrollEventKind,
    pub meta: Meta,
    pub position: Point,
}
const impl ScrollEvent {
    #[allow(non_snake_case)]
    #[must_use]
    pub fn Move(button: ScrollButton) -> Self {
        Self {
            button,
            kind: ScrollEventKind::Move,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }

    #[allow(non_snake_case)]
    #[must_use]
    pub fn End(button: ScrollButton) -> Self {
        Self {
            button,
            kind: ScrollEventKind::End,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }
    
    #[inline]
    pub fn is_move(&self) -> bool {
        self.kind == ScrollEventKind::Move
    }
    
    #[inline]
    pub fn is_end(&self) -> bool {
        self.kind == ScrollEventKind::End
    }
}

impl EventLike for ScrollEvent {}

impl WithMeta for ScrollEvent {
    fn meta(&self) -> Meta {
        self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}
impl WithButton for ScrollEvent {
    type Button = ScrollButton;
    fn button(&self) -> &Self::Button {
        &self.button
    }
    fn button_mut(&mut self) -> &mut Self::Button {
        &mut self.button
    }
}

impl Display for ScrollEvent {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if !self.meta.is_empty() {
            write!(f, "{} {}+{}", self.position, self.meta, self.button.label())
        } else {
            write!(f, "{} {}", self.position, self.button.label())
        }
    }
}
#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollButton {
    #[default]
    Up,
    Down,
    Left,
    Right,
}

const impl ScrollButton {
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            ScrollButton::Up => Cow::Borrowed("Up"),
            ScrollButton::Down => Cow::Borrowed("Down"),
            ScrollButton::Left => Cow::Borrowed("Left"),
            ScrollButton::Right => Cow::Borrowed("Right"),
        }
    }

    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            ScrollButton::Up => Some(Cow::Borrowed("↑")),
            ScrollButton::Down => Some(Cow::Borrowed("↓")),
            ScrollButton::Left => Some(Cow::Borrowed("←")),
            ScrollButton::Right => Some(Cow::Borrowed("→")),
        }
    }
}

impl Display for ScrollEventKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            ScrollEventKind::Move => write!(f, "Scrollmove"),
            ScrollEventKind::End => write!(f, "Scrollend"),
        }
    }
}