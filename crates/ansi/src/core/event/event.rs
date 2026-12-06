use crate::CsiSequence;
use crate::DcsSequence;
use crate::EscSequence;
use crate::ScrollEvent;
use crate::Sequence;
use crate::{ColorScheme, Key, Meta, ScrollButton, ScrollEventKind};
use crate::{KeyEvent, Mode, Setting};
use crate::{PointerButton, PointerEvent};
use derive_more::From;
use geometry::{Point, Size};
use maybe::Maybe;
use std::fmt::{Debug, Formatter};
use utils::Variants;

/// A terminal event, decoded from input sequences or synthesized by the
/// terminal (resize, focus, blur).
///
/// The constructors ([`Event::Keydown`], [`Event::Pointermove`], …) build
/// events with default modifier state; adjust it with the
/// [`WithMeta`](crate::WithMeta) and
/// [`WithButton`](crate::WithButton) methods.
#[derive(From, Clone, PartialEq, Eq, Variants)]
pub enum Event {
    /// A named key on the keyboard
    Key(KeyEvent),
    /// A mouse event.
    Pointer(PointerEvent),
    /// A scroll event.
    Scroll(ScrollEvent),

    /// A terminal resize event.
    Resize(Size),
    /// A focus event.
    Focus,
    /// A blur event.
    Blur,
    /// A color scheme change event.
    ColorScheme(ColorScheme),

    /// A mode report event.
    Report(Mode, Setting),

    /// A sequence.
    #[variants(Csi(CsiSequence), Esc(EscSequence), Dcs(DcsSequence))]
    Sequence(Sequence),

    /// An unrecognized event.
    Unknown,
}

#[allow(non_snake_case)]
impl Event {
    /// Wraps a value convertible into an [`Event`].
    #[inline]
    pub fn new(event: impl Into<Self>) -> Self {
        event.into()
    }

    /// A key-press event for `key`.
    #[inline]
    pub fn Keydown(key: impl Into<Key>) -> Self {
        Event::Key(KeyEvent::Down(key))
    }

    /// A key-release event for `key`.
    #[must_use]
    pub fn Keyup(key: impl Into<Key>) -> Self {
        Event::Key(KeyEvent::Up(key))
    }

    /// A pointer-button-press event for `button`.
    #[must_use]
    pub fn Pointerdown(button: PointerButton) -> Self {
        Event::Pointer(PointerEvent::Down(button))
    }

    /// A pointer-move event to `position`.
    #[must_use]
    pub fn Pointermove(position: Point) -> Self {
        Event::Pointer(PointerEvent::Move(position))
    }

    /// A pointer-button-release event for `button`.
    #[must_use]
    pub fn Pointerup(button: PointerButton) -> Self {
        Event::Pointer(PointerEvent::Up(button))
    }

    /// A pointer-cancellation event at `position`.
    #[must_use]
    pub fn Pointercancel(position: Point) -> Self {
        Event::Pointer(PointerEvent::Cancel(position))
    }

    /// A pointer-enter event at `position`.
    #[must_use]
    pub fn Pointerenter(position: Point) -> Self {
        Event::Pointer(PointerEvent::Enter(position))
    }

    /// A pointer-leave event at `position`.
    #[must_use]
    pub fn Pointerleave(position: Point) -> Self {
        Event::Pointer(PointerEvent::Leave(position))
    }

    /// A pointer-over event at `position`.
    #[must_use]
    pub fn Pointerover(position: Point) -> Self {
        Event::Pointer(PointerEvent::Over(position))
    }

    /// A pointer-out event at `position`.
    #[must_use]
    pub fn Pointerout(position: Point) -> Self {
        Event::Pointer(PointerEvent::Out(position))
    }

    /// A scroll-move event with `button`.
    #[must_use]
    pub fn Scrollmove(button: ScrollButton) -> Self {
        Event::Scroll(ScrollEvent {
            button,
            kind: ScrollEventKind::Move,
            meta: Meta::empty(),
            position: Point::default(),
        })
    }

    /// A scroll-end event with `button`.
    #[must_use]
    pub fn Scrollend(button: ScrollButton) -> Self {
        Event::Scroll(ScrollEvent {
            button,
            kind: ScrollEventKind::End,
            meta: Meta::empty(),
            position: Point::default(),
        })
    }

    /// A terminal-resize event with `res`.
    pub fn Resize(size: Size) -> Self {
        Event::Resize(size)
    }
    /// A focus-gained event.
    pub fn Focus() -> Self {
        Event::Focus
    }
    /// A focus-lost event.
    pub fn Blur() -> Self {
        Event::Blur
    }

    /// A color-scheme-change event with `scheme`.
    pub fn ColorScheme(scheme: ColorScheme) -> Self {
        Event::ColorScheme(scheme)
    }

    /// An event carrying a raw [`Sequence`] that has no dedicated variant.
    pub fn Other(seq: Sequence) -> Self {
        Event::Sequence(seq)
    }
}

impl PartialEq<KeyEvent> for Event {
    fn eq(&self, other: &KeyEvent) -> bool {
        match self {
            Event::Key(k) => k == other,
            _ => false,
        }
    }
}

impl PartialEq<PointerEvent> for Event {
    fn eq(&self, other: &PointerEvent) -> bool {
        match self {
            Event::Pointer(p) => p == other,
            _ => false,
        }
    }
}

impl PartialEq<ScrollEvent> for Event {
    fn eq(&self, other: &ScrollEvent) -> bool {
        match self {
            Event::Scroll(s) => s == other,
            _ => false,
        }
    }
}

impl PartialEq<Size> for Event {
    fn eq(&self, other: &Size) -> bool {
        match self {
            Event::Resize(s) => s == other,
            _ => false,
        }
    }
}

impl PartialEq<ColorScheme> for Event {
    fn eq(&self, other: &ColorScheme) -> bool {
        match self {
            Event::ColorScheme(s) => s == other,
            _ => false,
        }
    }
}

impl PartialEq<Sequence> for Event {
    fn eq(&self, other: &Sequence) -> bool {
        match self {
            Event::Sequence(s) => s == other,
            _ => false,
        }
    }
}

impl PartialEq<Event> for KeyEvent {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Key(k) => self == k,
            _ => false,
        }
    }
}

impl PartialEq<Event> for PointerEvent {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Pointer(p) => p == self,
            _ => false,
        }
    }
}

impl PartialEq<Event> for ScrollEvent {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Scroll(s) => s == self,
            _ => false,
        }
    }
}

impl PartialEq<Event> for Size {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Resize(s) => self == s,
            _ => false,
        }
    }
}

impl PartialEq<Event> for ColorScheme {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::ColorScheme(s) => s == self,
            _ => false,
        }
    }
}

impl PartialEq<Event> for Sequence {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Sequence(s) => self == s,
            _ => false,
        }
    }
}

impl Debug for Event {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Event::Key(event) => f
                .debug_tuple(&format!("Event::{}", event.kind))
                .field(&format_args!("{event}"))
                .finish(),
            Event::Pointer(event) => f
                .debug_tuple(&format!("Event::{}", event.kind))
                .field(&format_args!("{event}"))
                .finish(),
            Event::Scroll(event) => f
                .debug_tuple(&format!("Event::{}", event.kind))
                .field(&format_args!("{event}"))
                .finish(),
            Event::Resize(event) => f.debug_tuple("Event::Resize").field(event).finish(),
            Event::Focus => f.debug_tuple("Event::Focus").finish(),
            Event::Blur => f.debug_tuple("Event::Blur").finish(),
            Event::ColorScheme(scheme) => {
                f.debug_tuple("Event::ColorScheme").field(scheme).finish()
            }
            Event::Report(mode, setting) => f
                .debug_tuple("Event::Report")
                .field(mode)
                .field(setting)
                .finish(),
            Event::Sequence(seq) => match seq {
                Sequence::Csi(csi) => f
                    .debug_tuple("Event::Csi")
                    .field(&format_args!("{csi:?}"))
                    .finish(),
                Sequence::Esc(esc) => f
                    .debug_tuple("Event::Esc")
                    .field(&format_args!("{esc:?}"))
                    .finish(),
                Sequence::Dcs(dcs) => f
                    .debug_tuple("Event::Dcs")
                    .field(&format_args!("{dcs:?}"))
                    .finish(),
                Sequence::Osc(osc) => f
                    .debug_tuple("Event::Osc")
                    .field(&format_args!("{osc:?}"))
                    .finish(),
            },
            Event::Unknown => f.debug_tuple("Event::Unknown").finish(),
        }
    }
}
