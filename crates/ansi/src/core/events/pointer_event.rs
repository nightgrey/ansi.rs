use crate::{EventLike, WithMeta, Meta, WithButton, KeyEvent, Key};
use geometry::Point;

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct PointerEvent {
    pub button: PointerButton,
    pub kind: PoinerEventKind,
    pub meta: Meta,
    pub position: Point,
}

const impl PointerEvent {
    #[must_use]
    pub fn Up(button: PointerButton) -> Self {
        Self {
            button,
            kind: PoinerEventKind::Up,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }
    #[must_use]
    pub fn Down(button: PointerButton) -> Self {
        Self {
            button,
            kind: PoinerEventKind::Down,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }

    #[must_use]
    pub fn Move(position: Point) -> Self {
        Self {
            kind: PoinerEventKind::Move,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Cancel(position: Point) -> Self {
        Self {
            kind: PoinerEventKind::Cancel,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Enter(position: Point) -> Self {
        Self {
            kind: PoinerEventKind::Enter,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Leave(position: Point) -> Self {
        Self {
            kind: PoinerEventKind::Leave,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Over(position: Point) -> Self {
        Self {
            kind: PoinerEventKind::Over,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Out(position: Point) -> Self {
        Self {
            kind: PoinerEventKind::Out,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn at(mut self, position: Point) -> Self {
        self.position = position;
        self
    }
}

impl EventLike for PointerEvent {}
impl WithButton for PointerEvent {
    type Button = PointerButton;
    fn button(&self) -> &Self::Button {
        &self.button
    }
    fn button_mut(&mut self) -> &mut Self::Button {
        &mut self.button
    }
}

impl WithMeta for PointerEvent {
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
#[derive_const(Clone, PartialEq, Eq)]
pub enum PoinerEventKind {
    Up,
    Down,

    Over,
    Out,

    Enter,
    Leave,

    Move,
    Cancel,
}
