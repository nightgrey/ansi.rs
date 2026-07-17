use crate::{EventLike, WithMeta, Meta, WithButton, PointerEvent, PointerButton};
use geometry::Point;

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
#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollButton {
    #[default]
    Up,
    Down,
    Left,
    Right,
}

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollEventKind {
    #[default]
    Move,
    End,
}
