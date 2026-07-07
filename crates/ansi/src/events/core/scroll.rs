use crate::{GeneralEvent, Meta, MetaEvent, PointerEvent};
use geometry::Point;

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct ScrollEvent {
    pub button: ScrollButton,
    pub kind: ScrollKind,
    pub meta: Meta,
    pub position: Point,
}

impl GeneralEvent for ScrollEvent {
}

impl MetaEvent for ScrollEvent {
    fn meta(&self) -> Meta {
        self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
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
pub enum ScrollKind {
    #[default]
    Move,
    End,
}
