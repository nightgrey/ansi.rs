use crate::{EventLike, Meta, WithButton, WithMeta};
use geometry::Point;
use std::borrow::Cow;
use std::fmt;
use std::fmt::{Display, Formatter};

/// A mouse/pointer event: a button press/release, a move, or a
/// window-boundary crossing.
#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct PointerEvent {
    /// The button involved (for press/release events).
    pub button: PointerButton,
    /// What happened (down, up, move, …).
    pub kind: PointerEventKind,
    /// Modifier and lock state at the time of the event.
    pub meta: Meta,
    /// The cell the event occurred at.
    pub position: Point,
}

const impl PointerEvent {
    /// A pointer-button-release event for `button`.
    #[must_use]
    pub fn Up(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerEventKind::Up,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }
    /// A pointer-button-press event for `button`.
    #[must_use]
    pub fn Down(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerEventKind::Down,
            meta: Meta::empty(),
            position: Point::default(),
        }
    }

    /// A pointer-move event to `position`.
    #[must_use]
    pub fn Move(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Move,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    /// A pointer-cancellation event at `position`.
    #[must_use]
    pub fn Cancel(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Cancel,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    /// A pointer-enter event at `position` (entered the window).
    #[must_use]
    pub fn Enter(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Enter,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    /// A pointer-leave event at `position` (left the window).
    #[must_use]
    pub fn Leave(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Leave,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    /// A pointer-over event at `position` (hover, button held).
    #[must_use]
    pub fn Over(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Over,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    /// A pointer-out event at `position` (stopped hovering, button held).
    #[must_use]
    pub fn Out(position: Point) -> Self {
        Self {
            kind: PointerEventKind::Out,
            position,
            meta: Meta::empty(),
            button: PointerButton::None,
        }
    }

    /// Returns the event at `position`, consuming it.
    #[must_use]
    pub fn at(mut self, position: Point) -> Self {
        self.position = position;
        self
    }

    #[inline]
    /// true if this is a button-press ([`PointerEventKind::Down`]).
    pub fn is_down(&self) -> bool {
        self.kind == PointerEventKind::Down
    }

    #[inline]
    /// true if this is a button-release ([`PointerEventKind::Up`]).
    pub fn is_up(&self) -> bool {
        self.kind == PointerEventKind::Up
    }

    #[inline]
    /// true if this is a cancellation ([`PointerEventKind::Cancel`]).
    pub fn is_cancel(&self) -> bool {
        self.kind == PointerEventKind::Cancel
    }

    #[inline]
    /// true if this is an enter ([`PointerEventKind::Enter`]).
    pub fn is_enter(&self) -> bool {
        self.kind == PointerEventKind::Enter
    }

    #[inline]
    /// true if this is a leave ([`PointerEventKind::Leave`]).
    pub fn is_leave(&self) -> bool {
        self.kind == PointerEventKind::Leave
    }

    #[inline]
    /// true if this is an over ([`PointerEventKind::Over`]).
    pub fn is_over(&self) -> bool {
        self.kind == PointerEventKind::Over
    }

    #[inline]
    /// true if this is an out ([`PointerEventKind::Out`]).
    pub fn is_out(&self) -> bool {
        self.kind == PointerEventKind::Out
    }

    /// The button's label (empty for move and friends).
    pub fn label(&self) -> Cow<'_, str> {
        self.button.label()
    }

    /// The button's icon, if any.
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
/// A mouse button, including the wheel directions.
#[derive(Debug, Copy)]
#[derive_const(Clone, PartialOrd, PartialEq, Eq, Default)]
pub enum PointerButton {
    /// No button (move, enter, leave, …).
    #[default]
    None,
    /// The primary button.
    Left,
    /// The middle button (wheel click).
    Middle,
    /// The secondary button.
    Right,
    /// The wheel, rolled up.
    WheelUp,
    /// The wheel, rolled down.
    WheelDown,
    /// The wheel, rolled left.
    WheelLeft,
    /// The wheel, rolled right.
    WheelRight,
    /// The backward button (browser-style).
    Backward,
    /// The forward button (browser-style).
    Forward,
    /// Button 10 (the 9th auxiliary button).
    Button10,
    /// Button 11 (the 10th auxiliary button).
    Button11,
}

const impl PointerButton {
    /// A short, human-readable name for this button.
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

    /// An icon for this button; buttons have none.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        None
    }
}

/// What happened in a [`PointerEvent`].
#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum PointerEventKind {
    /// A button was released.
    Up,
    /// A button was pressed.
    Down,

    /// The pointer hovered while a button was held.
    Over,
    /// The pointer stopped hovering while a button was held.
    Out,

    /// The pointer entered the terminal window.
    Enter,
    /// The pointer left the terminal window.
    Leave,

    /// The pointer moved.
    Move,
    /// The pointer event was cancelled.
    Cancel,
}

const impl PointerEventKind {
    /// A short, human-readable name for this kind.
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

    /// An icon for this kind, if any.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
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
