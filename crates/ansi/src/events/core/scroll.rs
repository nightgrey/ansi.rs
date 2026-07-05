use crate::Meta;
use geometry::Point;

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct ScrollEvent {
    pub button: ScrollButton,
    pub kind: ScrollKind,
    pub meta: Meta,
    pub position: Point,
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
