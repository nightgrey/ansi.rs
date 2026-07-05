use derive_more::From;
use geometry::{Point, Size};
use crate::{Code, ColorScheme};
use crate::events::events::key::KeyEvent;
use crate::events::events::pointer::{PointerButton, PointerEvent};
use crate::events::events::scroll::ScrollEvent;
use crate::models::sequences::Sequence;

#[derive(Debug, Clone, PartialEq, Eq, From)]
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

    // /// An unknown sequence.
    Sequence(Sequence), // @TODO: Finalize.
}

impl Event {
    pub fn Keydown(code: Code) -> Self {
        Event::Key(KeyEvent::Down(code))
    }

    pub fn Keyup(code: Code) -> Self {
        Event::Key(KeyEvent::Up(code))
    }

    pub fn Pointerdown(button: PointerButton) -> Self {
        Event::Pointer(PointerEvent::Down(button))
    }

    pub fn Pointermove(position: Point) -> Self {
        Event::Pointer(PointerEvent::Move(position))
    }

    pub fn Pointerup(button: PointerButton) -> Self {
        Event::Pointer(PointerEvent::Up(button))
    }

    pub fn Pointercancel(position: Point) -> Self {
        Event::Pointer(PointerEvent::Cancel(position))
    }

    pub fn Pointerenter(position: Point) -> Self {
        Event::Pointer(PointerEvent::Enter(position))
    }

    pub fn Pointerleave(position: Point) -> Self {
        Event::Pointer(PointerEvent::Leave(position))
    }

    pub fn Pointerover(position: Point) -> Self {
        Event::Pointer(PointerEvent::Over(position))
    }

    pub fn Pointerout(position: Point) -> Self {
        Event::Pointer(PointerEvent::Out(position))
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