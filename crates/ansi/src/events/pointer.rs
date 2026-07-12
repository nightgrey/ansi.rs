use crate::{GeneralEvent, Meta, MetaEvent};
use geometry::Point;

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq, Default)]
pub struct PointerEvent {
    pub button: PointerButton,
    pub kind: PointerKind,
    pub meta: Meta,
    pub position: Point,
}

const impl PointerEvent {
    #[must_use]
    pub fn Up(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerKind::Up,
            ..Default::default()
        }
    }
    #[must_use]
    pub fn Down(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerKind::Down,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn Move(position: Point) -> Self {
        Self {
            kind: PointerKind::Move,
            position,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn Cancel(position: Point) -> Self {
        Self {
            kind: PointerKind::Cancel,
            position,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn Enter(position: Point) -> Self {
        Self {
            kind: PointerKind::Enter,
            position,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn Leave(position: Point) -> Self {
        Self {
            kind: PointerKind::Leave,
            position,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn Over(position: Point) -> Self {
        Self {
            kind: PointerKind::Over,
            position,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn Out(position: Point) -> Self {
        Self {
            kind: PointerKind::Out,
            position,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn at(mut self, position: Point) -> Self {
        self.position = position;
        self
    }
}

impl GeneralEvent for PointerEvent {}

impl MetaEvent for PointerEvent {
    fn meta(&self) -> Meta {
        self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialOrd, PartialEq, Eq, Default)]
pub enum PointerButton {
    #[default]
    None,
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
    Backward,
    Forward,
    Button10,
    Button11,
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq, Default)]
pub enum PointerKind {
    Up,
    #[default]
    Down,

    Over,
    Out,

    Enter,
    Leave,

    Move,
    Cancel,
}
