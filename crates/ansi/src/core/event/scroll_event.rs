use crate::{EventLike, Meta, WithButton, WithMeta};
use geometry::Point;
use std::borrow::Cow;
use std::fmt;
use std::fmt::{Display, Formatter};

/// What happened in a [`ScrollEvent`].
#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollEventKind {
    /// The view is scrolling.
    #[default]
    Move,
    /// Scrolling finished.
    End,
}

const impl ScrollEventKind {
    /// A short, human-readable name for this kind.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            ScrollEventKind::Move => Cow::Borrowed("Move"),
            ScrollEventKind::End => Cow::Borrowed("End"),
        }
    }

    /// An icon for this kind, if any.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            ScrollEventKind::Move => Some(Cow::Borrowed("↕  ")),
            ScrollEventKind::End => Some(Cow::Borrowed("CANCEL")),
        }
    }
}

/// A scroll event: the view is moving or scrolling has ended.
#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct ScrollEvent {
    /// Which direction the wheel moved.
    pub button: ScrollButton,
    /// What happened (move or end).
    pub kind: ScrollEventKind,
    /// Modifier and lock state at the time of the event.
    pub meta: Meta,
    /// The cell the event occurred at.
    pub position: Point,
}
const impl ScrollEvent {
    /// A scroll-move event with `button`.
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

    /// A scroll-end event with `button`.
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

    /// true if the view is scrolling.
    #[inline]
    pub fn is_move(&self) -> bool {
        self.kind == ScrollEventKind::Move
    }

    /// true if scrolling has ended.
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
/// The direction a scroll wheel moved.
#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollButton {
    /// Scrolled up.
    #[default]
    Up,
    /// Scrolled down.
    Down,
    /// Scrolled left.
    Left,
    /// Scrolled right.
    Right,
}

const impl ScrollButton {
    /// A short, human-readable name for this direction.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            ScrollButton::Up => Cow::Borrowed("Up"),
            ScrollButton::Down => Cow::Borrowed("Down"),
            ScrollButton::Left => Cow::Borrowed("Left"),
            ScrollButton::Right => Cow::Borrowed("Right"),
        }
    }

    /// An icon for this direction.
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
