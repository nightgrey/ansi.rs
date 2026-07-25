use std::borrow::Cow;
use std::fmt;
use std::fmt::{Display, Formatter};
use crate::{EventLike, WithMeta, Meta, WithButton, KeyEvent, Key, KeyEventKind};
use geometry::Point;

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct PointerEvent {
    pub button: PointerButton,
    pub kind: PointerEventKind,
    pub meta: Meta,
    pub position: Point,
}

const impl PointerEvent {
    #[must_use]
    pub fn Up(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerEventKind::Up,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }
    #[must_use]
    pub fn Down(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerEventKind::Down,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }

    #[must_use]
    pub fn Move(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Move,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Cancel(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Cancel,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Enter(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Enter,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Leave(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Leave,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Over(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Over,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    #[must_use]
    pub fn Out(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Out,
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

    #[inline]
    pub fn is_down(&self) -> bool {
        self.kind == PointerEventKind::Down
    }

    #[inline]
    pub fn is_up(&self) -> bool {
        self.kind == PointerEventKind::Up
    }


    #[inline]
    pub fn is_cancel(&self) -> bool {
        self.kind == PointerEventKind::Cancel
    }

    #[inline]
    pub fn is_enter(&self) -> bool {
        self.kind == PointerEventKind::Enter
    }

    #[inline]
    pub fn is_leave(&self) -> bool {
        self.kind == PointerEventKind::Leave
    }

    #[inline]
    pub fn is_over(&self) -> bool {
        self.kind == PointerEventKind::Over
    }

    #[inline]
    pub fn is_out(&self) -> bool {
        self.kind == PointerEventKind::Out
    }

    pub fn label(&self) -> Cow<'_, str> {
        self.button.label()
    }

    pub fn icon(&self) -> Option<Cow<'_, str>> {
        self.button.icon()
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
impl Display for PointerEvent {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if !self.meta.is_empty() {
            write!(f, "{} {}+{}", self.position, self.meta, self.button.label())
        } else {
            write!(f, "{} {}", self.position, self.button.label())
        }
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

const impl PointerButton {
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            PointerButton::None => Cow::Borrowed(""),
            PointerButton::Left => Cow::Borrowed("Left"),
            PointerButton::Middle => Cow::Borrowed("Middle"),
            PointerButton::Right => Cow::Borrowed("Right"),
            PointerButton::WheelUp => Cow::Borrowed("Wheel up"),
            PointerButton::WheelDown => Cow::Borrowed("Wheel down"),
            PointerButton::WheelLeft => Cow::Borrowed("Wheel left"),
            PointerButton::WheelRight => Cow::Borrowed("Wheel right"),
            PointerButton::Backward => Cow::Borrowed("Backward"),
            PointerButton::Forward => Cow::Borrowed("Forward"),
            PointerButton::Button10 => Cow::Borrowed("Button 10"),
            PointerButton::Button11 => Cow::Borrowed("Button 11"),
        }
    }

    pub fn icon(&self) -> Option<Cow<'_, str>> {
        None
    }
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum PointerEventKind {
    Up,
    Down,

    Over,
    Out,

    Enter,
    Leave,

    Move,
    Cancel,
}


const impl PointerEventKind {
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            PointerEventKind::Up => Cow::Borrowed("Up"),
            PointerEventKind::Down => Cow::Borrowed("Down"),
            PointerEventKind::Over => Cow::Borrowed("Over"),
            PointerEventKind::Out => Cow::Borrowed("Out"),
            PointerEventKind::Enter => Cow::Borrowed("Enter"),
            PointerEventKind::Leave => Cow::Borrowed("Leave"),
            PointerEventKind::Move => Cow::Borrowed("Move"),
            PointerEventKind::Cancel => Cow::Borrowed("Cancel"),
        }
    }

    pub fn icon(&self) -> Option<Cow<str>> {
        match self {
            PointerEventKind::Up => Some(Cow::Borrowed("↑")),
            PointerEventKind::Down => Some(Cow::Borrowed("↓")),
            PointerEventKind::Over => Some(Cow::Borrowed("↔")),
            PointerEventKind::Out => Some(Cow::Borrowed("↔")),
            PointerEventKind::Enter => Some(Cow::Borrowed("↗")),
            PointerEventKind::Leave => Some(Cow::Borrowed("↘")),
            PointerEventKind::Move => Some(Cow::Borrowed("↕")),
            PointerEventKind::Cancel => Some(Cow::Borrowed("CANCEL")),
        }
    }
}

impl Display for PointerEventKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            PointerEventKind::Up => write!(f, "Pointerup"),
            PointerEventKind::Down => write!(f, "Pointerdown"),
            PointerEventKind::Over => write!(f, "Pointerover"),
            PointerEventKind::Out => write!(f, "Pointerout"),
            PointerEventKind::Enter => write!(f, "Pointerenter"),
            PointerEventKind::Leave => write!(f, "Pointerleave"),
            PointerEventKind::Move => write!(f, "Pointermove"),
            PointerEventKind::Cancel => write!(f, "Pointercancel"),
        }
    }
}