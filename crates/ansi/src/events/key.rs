use crate::{GeneralEvent, Meta, MetaEvent};
use compact_str::CompactString;

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: Key,
    pub kind: KeyKind,
    pub meta: Meta,
    pub repeat: bool,
}

impl KeyEvent {
    #[allow(non_snake_case)]
    #[must_use]
    pub fn Up(code: Key) -> Self {
        Self {
            code,
            kind: KeyKind::Up,
            ..Default::default()
        }
    }

    #[allow(non_snake_case)]
    #[must_use]
    pub fn Down(code: Key) -> Self {
        Self {
            code,
            kind: KeyKind::Down,
            ..Default::default()
        }
    }

    pub fn map(mut self, f: impl FnOnce(Key) -> Key) -> Self {
        self.code = f(self.code);
        self
    }

    #[must_use]
    pub fn with(mut self, c: char) -> Self {
        self.code = Key::Char(c);
        self
    }
}

impl GeneralEvent for KeyEvent {}

impl MetaEvent for KeyEvent {
    fn meta(&self) -> Meta {
        self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

#[derive(Default, Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum KeyKind {
    Up,
    #[default]
    Down,
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub enum Key {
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
    Media(MediaKey),
    Keypad(KeypadKey),
    Modifier(ModifierKey),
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
pub enum MediaKey {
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
pub enum KeypadKey {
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

/// A modifier key reported as a key event of its own (Kitty keyboard
/// protocol with "report all keys as escape codes" enabled).
#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum ModifierKey {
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
