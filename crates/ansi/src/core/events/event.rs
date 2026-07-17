use std::fmt;
use std::fmt::{Debug};
use crate::KeyEvent;
use crate::ScrollEvent;
use crate::Sequence;
use crate::{ColorScheme, Key, Meta, ScrollButton, ScrollEventKind};
use crate::{PointerButton, PointerEvent};
use derive_more::From;
use geometry::{Point, Size};

#[derive(Debug, From, Clone, PartialEq, Eq)]
pub enum Event {
    /// A named key on the keyboard
    Key(KeyEvent),
    /// A mouse event.
    Pointer(PointerEvent),
    // /// A scroll event.
    Scroll(ScrollEvent),

    /// A terminal resize event.
    Resize(Size),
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

    /// An unknown sequence.
    Other(Sequence),
    Unknown,
}

impl Event {
    #[inline]
    pub fn new(event: impl Into<Self>) -> Self {
        event.into()
    }

    #[inline]
    pub fn Keydown(code: Key) -> Self {
        Event::Key(KeyEvent::Down(code))
    }

    #[must_use]
    pub fn Keyup(code: Key) -> Self {
        Event::Key(KeyEvent::Up(code))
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
    pub fn Scroll(button: ScrollButton) -> Self {
        Self::Scrollmove(button)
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
        matches!(self, Event::Other(_))
    }
    
    pub fn unwrap_other(&self) -> Sequence {
        match self {
            Event::Other(seq) => seq.clone(),
            _ => panic!("Event is not Other"),
        }
    }
    
    pub fn is_unknown(&self) -> bool {
        matches!(self, Event::Unknown)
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
            Event::Other(s) => s == other,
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
            Event::Other(s) => self == s,
            _ => false,
        }
    }
}
