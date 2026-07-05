use crate::models::sequences::Sequence;
use compact_str::CompactString;
use derive_more::From;
use geometry::{Point, Size};
use utils::const_bitflags;

#[derive(Debug, Clone)]
#[derive_const(PartialEq, Eq)]
/// A color scheme change event.
pub enum ColorScheme {
    Dark,
    Light,
}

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

impl PartialEq<Event> for KeyEvent {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Key(k) => self == k,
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

impl PartialEq<Event> for PointerEvent {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Pointer(p) => p == self,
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

impl PartialEq<Event> for ScrollEvent {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Scroll(s) => s == self,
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

impl PartialEq<Event> for Size {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Resize(s) => self == s,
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

impl PartialEq<Event> for ColorScheme {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::ColorScheme(s) => s == self,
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

impl PartialEq<Event> for Sequence {
    fn eq(&self, other: &Event) -> bool {
        match other {
            Event::Sequence(s) => self == s,
            _ => false,
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: Code,
    pub kind: KeyKind,
    pub meta: Meta,
    pub repeat: bool,
}

impl KeyEvent {
    pub fn Up(code: Code) -> Self {
        Self {
            code,
            kind: KeyKind::Up,
            ..Default::default()
        }
    }
    pub fn Down(code: Code) -> Self {
        Self {
            code,
            kind: KeyKind::Down,
            ..Default::default()
        }
    }

    pub fn with_meta(mut self, meta: Meta) -> Self {
        self.meta = meta;
        self
    }
}

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum KeyKind {
    Up,
    #[default]
    Down,
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq, Default)]
pub struct PointerEvent {
    pub button: PointerButton,
    pub kind: PointerKind,
    pub meta: Meta,
    pub position: Point,
}

const impl PointerEvent {
    pub fn Up(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerKind::Up,
            ..Default::default()
        }
    }
    pub fn Down(button: PointerButton) -> Self {
        Self {
            button,
            kind: PointerKind::Down,
            ..Default::default()
        }
    }

    pub fn Move(position: Point) -> Self {
        Self {
            kind: PointerKind::Move,
            position,
            ..Default::default()
        }
    }

    pub fn Cancel(position: Point) -> Self {
        Self {
            kind: PointerKind::Cancel,
            position,
            ..Default::default()
        }
    }

    pub fn Enter(position: Point) -> Self {
        Self {
            kind: PointerKind::Enter,
            position,
            ..Default::default()
        }
    }

    pub fn Leave(position: Point) -> Self {
        Self {
            kind: PointerKind::Leave,
            position,
            ..Default::default()
        }
    }

    pub fn Over(position: Point) -> Self {
        Self {
            kind: PointerKind::Over,
            position,
            ..Default::default()
        }
    }

    pub fn Out(position: Point) -> Self {
        Self {
            kind: PointerKind::Out,
            position,
            ..Default::default()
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

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub struct ScrollEvent {
    pub button: ScrollButton,
    pub kind: ScrollKind,
    pub meta: Meta,
    pub position: Point,
}

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollButton {
    #[default]
    Up,
    Down,
    Left,
    Right,
}

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ScrollKind {
    #[default]
    Move,
    End,
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub enum Code {
    #[default]
    Null,
    Char(char),
    Extended(CompactString),

    Left,
    Right,
    Up,
    Down,

    Space,
    Enter,
    Backspace,
    Escape,
    Tab,
    Begin,
    CapsLock,
    Delete,
    End,
    Find,
    Select,

    F(u8),

    Home,
    Insert,
    Media(MediaCode),
    Keypad(KeypadCode),
    Modifier(ModifierCode),
    Menu,

    NumLock,
    PageDown,
    PageUp,
    Pause,
    PrintScreen,
    ScrollLock,
}
#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum MediaCode {
    #[default]
    None,

    FastForward,
    LowerVolume,
    MuteVolume,
    Pause,
    Play,
    PlayPause,
    RaiseVolume,
    Record,
    Reverse,
    Rewind,
    Stop,
    TrackNext,
    TrackPrevious,
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
/// A key on the numeric keypad.
pub enum KeypadCode {
    /// A keypad digit, `0`-`9`.
    Digit(u8),

    Enter,
    Equal,
    Multiply,
    Plus,
    Minus,
    Decimal,
    Divide,
    Comma,

    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Insert,
    Delete,
    Begin,
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
/// A modifier key reported as a key event of its own (Kitty keyboard
/// protocol with "report all keys as escape codes" enabled).
pub enum ModifierCode {
    LeftShift,
    LeftCtrl,
    LeftAlt,
    LeftSuper,
    LeftHyper,
    LeftMeta,
    RightShift,
    RightCtrl,
    RightAlt,
    RightSuper,
    RightHyper,
    RightMeta,
    IsoLevel3Shift,
    IsoLevel5Shift,
}

const_bitflags!(pub struct Meta(u16) {
    Shift = 0,
    Ctrl = 1,
    Alt = 2,
    Super = 3,
    Hyper = 4,
    Meta = 5,
    CapsLock = 6,
    NumLock = 7,
    ScrollLock = 8,
    Keypad = 9,
});
