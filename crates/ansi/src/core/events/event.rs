use crate::ScrollEvent;
use crate::Sequence;
use crate::{ColorScheme, Key, Meta, ScrollButton, ScrollEventKind};
use crate::{KeyEvent, Mode, ModeSetting, Resize};
use crate::{PointerButton, PointerEvent};
use derive_more::From;
use geometry::{Point, Size};
use std::fmt::{Debug, Formatter};

#[derive(From, Clone, PartialEq, Eq)]
pub enum Event {
    /// A named key on the keyboard
    Key(KeyEvent),
    /// A mouse event.
    Pointer(PointerEvent),
    // /// A scroll event.
    Scroll(ScrollEvent),

    /// A terminal resize event.
    Resize(Resize),
    /// A focus event.
    Focus,
    /// A blur event.
    Blur,
    // /// A paste event.
    // Paste(PasteEvent),
    // /// A copy event.
    // Copy(CopyEvent),
    /// A color scheme change event.
    ColorScheme(ColorScheme),

    /// A mode report event.
    Report(Mode, ModeSetting),

    /// A sequence.
    Sequence(Sequence),

    /// An unrecognized event.
    Unknown,
}

#[allow(non_snake_case)]
impl Event {
    #[inline]
    pub fn new(event: impl Into<Self>) -> Self {
        event.into()
    }

    #[inline]
    pub fn Keydown(key: impl Into<Key>) -> Self {
        Event::Key(KeyEvent::Down(key))
    }

    #[must_use]
    pub fn Keyup(key: impl Into<Key>) -> Self {
        Event::Key(KeyEvent::Up(key))
    }

    #[must_use]
    pub fn Pointerdown(button: PointerButton) -> Self {
        Event::Pointer(PointerEvent::Down(button))
    }

    #[must_use]
    pub fn Pointermove(position: Point) -> Self {
        Event::Pointer(PointerEvent::Move(position))
    }

    #[must_use]
    pub fn Pointerup(button: PointerButton) -> Self {
        Event::Pointer(PointerEvent::Up(button))
    }

    #[must_use]
    pub fn Pointercancel(position: Point) -> Self {
        Event::Pointer(PointerEvent::Cancel(position))
    }

    #[must_use]
    pub fn Pointerenter(position: Point) -> Self {
        Event::Pointer(PointerEvent::Enter(position))
    }

    #[must_use]
    pub fn Pointerleave(position: Point) -> Self {
        Event::Pointer(PointerEvent::Leave(position))
    }

    #[must_use]
    pub fn Pointerover(position: Point) -> Self {
        Event::Pointer(PointerEvent::Over(position))
    }

    #[must_use]
    pub fn Pointerout(position: Point) -> Self {
        Event::Pointer(PointerEvent::Out(position))
    }

    #[must_use]
    pub fn Scrollmove(button: ScrollButton) -> Self {
        Event::Scroll(ScrollEvent {
            button,
            kind: ScrollEventKind::Move,
            meta: Meta::empty(),
            position: Point::default(),
        })
    }

    #[must_use]
    pub fn Scrollend(button: ScrollButton) -> Self {
        Event::Scroll(ScrollEvent {
            button,
            kind: ScrollEventKind::End,
            meta: Meta::empty(),
            position: Point::default(),
        })
    }

    pub fn Resize(res: Resize) -> Self {
        Event::Resize(res)
    }
    pub fn Focus() -> Self {
        Event::Focus
    }
    pub fn Blur() -> Self {
        Event::Blur
    }

    pub fn ColorScheme(scheme: ColorScheme) -> Self {
        Event::ColorScheme(scheme)
    }

    pub fn Other(seq: Sequence) -> Self {
        Event::Sequence(seq)
    }

    pub fn Unknown() -> Self {
        Event::Unknown
    }

    pub fn is_key(&self) -> bool {
        matches!(self, Event::Key(_))
    }

    pub fn is_pointer(&self) -> bool {
        matches!(self, Event::Pointer(_))
    }

    pub fn is_scroll(&self) -> bool {
        matches!(self, Event::Scroll(_))
    }

    pub fn is_resize(&self) -> bool {
        matches!(self, Event::Resize(_))
    }

    pub fn is_focus(&self) -> bool {
        matches!(self, Event::Focus)
    }

    pub fn is_blur(&self) -> bool {
        matches!(self, Event::Blur)
    }

    pub fn is_color_scheme(&self) -> bool {
        matches!(self, Event::ColorScheme(_))
    }

    pub fn is_other(&self) -> bool {
        matches!(self, Event::Sequence(_))
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Event::Unknown)
    }

    pub fn key(&self) -> Option<&KeyEvent> {
        if let Event::Key(key) = self {
            Some(key)
        } else {
            None
        }
    }

    pub fn pointer(&self) -> Option<&PointerEvent> {
        if let Event::Pointer(ptr) = self {
            Some(ptr)
        } else {
            None
        }
    }

    pub fn scroll(&self) -> Option<&ScrollEvent> {
        if let Event::Scroll(scroll) = self {
            Some(scroll)
        } else {
            None
        }
    }

    pub fn resize(&self) -> Option<&Resize> {
        if let Event::Resize(size) = self {
            Some(size)
        } else {
            None
        }
    }

    pub fn color_scheme(&self) -> Option<&ColorScheme> {
        if let Event::ColorScheme(scheme) = self {
            Some(scheme)
        } else {
            None
        }
    }

    pub fn other(self) -> Option<Sequence> {
        match self {
            Event::Sequence(seq) => Some(seq),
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
