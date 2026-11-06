use crate::Sequence;
use crate::{ColorScheme, Key, Meta, ScrollButton, ScrollEventKind};
use crate::{CsiSequence, EscSequence, ScrollEvent};
use crate::{KeyEvent, Mode, Resize, Setting};
use crate::{PointerButton, PointerEvent};
use derive_more::From;
use geometry::{Point, Size};
use std::fmt::{Debug, Formatter};
use std::marker::Destruct;

/// A terminal event, decoded from input sequences or synthesized by the
/// terminal (resize, focus, blur).
///
/// The constructors ([`Event::Keydown`], [`Event::Pointermove`], …) build
/// events with default modifier state; adjust it with the
/// [`WithMeta`](crate::WithMeta) and
/// [`WithButton`](crate::WithButton) methods.
#[derive(From, Clone, PartialEq, Eq)]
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

    /// An event that could not be recognized.
    pub fn Unknown() -> Self {
        Event::Unknown
    }

    /// true if this is a key event ([`Event::Key`]).
    pub fn is_key(&self) -> bool {
        matches!(self, Event::Key(_))
    }

    /// true if this is a pointer event ([`Event::Pointer`]).
    pub fn is_pointer(&self) -> bool {
        matches!(self, Event::Pointer(_))
    }

    /// true if this is a scroll event ([`Event::Scroll`]).
    pub fn is_scroll(&self) -> bool {
        matches!(self, Event::Scroll(_))
    }

    /// true if this is a resize event (`Event::Resize`).
    pub fn is_resize(&self) -> bool {
        matches!(self, Event::Resize(_))
    }

    /// true if this is a focus event (`Event::Focus`).
    pub fn is_focus(&self) -> bool {
        matches!(self, Event::Focus)
    }

    /// true if this is a blur event (`Event::Blur`).
    pub fn is_blur(&self) -> bool {
        matches!(self, Event::Blur)
    }

    /// true if this is a color-scheme event (`Event::ColorScheme`).
    pub fn is_color_scheme(&self) -> bool {
        matches!(self.color_scheme(), Some(_))
    }

    pub fn is_sequence(&self) -> bool {
        matches!(self.sequence(), Some(_))
    }
    pub fn is_sequence_and(&self, f: impl FnOnce(&Sequence) -> bool + Destruct) -> bool {
        match self.sequence() {
            None => false,
            Some(x) => f(x),
        }
    }
    pub fn is_csi_sequence(&self) -> bool {
        matches!(self.csi_sequence(), Some(_))
    }
    pub fn is_csi_sequence_and(&self, f: impl FnOnce(&CsiSequence) -> bool + Destruct) -> bool {
        match self.csi_sequence() {
            None => false,
            Some(x) => f(x),
        }
    }
    pub fn is_esc_sequence(&self) -> bool {
        matches!(self.esc_sequence(), Some(_))
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Event::Unknown)
    }

    /// The key, if this is a key event.
    pub fn key(&self) -> Option<&KeyEvent> {
        if let Event::Key(key) = self {
            Some(key)
        } else {
            None
        }
    }

    /// The pointer event, if this is a pointer event.
    pub fn pointer(&self) -> Option<&PointerEvent> {
        if let Event::Pointer(ptr) = self {
            Some(ptr)
        } else {
            None
        }
    }

    /// The scroll event, if this is a scroll event.
    pub fn scroll(&self) -> Option<&ScrollEvent> {
        if let Event::Scroll(scroll) = self {
            Some(scroll)
        } else {
            None
        }
    }

    /// The resize, if this is a resize event.
    pub fn resize(&self) -> Option<&Size> {
        if let Event::Resize(size) = self {
            Some(size)
        } else {
            None
        }
    }

    /// The new color scheme, if this is a color-scheme event.
    pub fn color_scheme(&self) -> Option<&ColorScheme> {
        if let Event::ColorScheme(scheme) = self {
            Some(scheme)
        } else {
            None
        }
    }

    pub fn sequence(&self) -> Option<&Sequence> {
        match self {
            Event::Sequence(seq) => Some(seq),
            _ => None,
        }
    }

    pub fn csi_sequence(&self) -> Option<&CsiSequence> {
        match self {
            Event::Sequence(Sequence::Csi(seq)) => Some(seq),
            _ => None,
        }
    }

    pub fn esc_sequence(&self) -> Option<&EscSequence> {
        match self {
            Event::Sequence(Sequence::Esc(seq)) => Some(seq),
            _ => None,
        }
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
