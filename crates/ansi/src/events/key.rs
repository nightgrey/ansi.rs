use std::str::FromStr;
use crate::{EventLike, Meta, HasMeta};
use compact_str::CompactString;

#[derive(Debug)]
#[derive(Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: Key,
    pub kind: KeyEventKind,
    pub meta: Meta,
    pub repeat: bool,
}

impl KeyEvent {
    #[allow(non_snake_case)]
    #[must_use]
    pub fn Up(code: impl Into<Key>) -> Self {
        Self {
            code: code.into(),
            kind: KeyEventKind::Up,
            repeat: false,
            meta: Meta::empty(),
        }
    }

    #[allow(non_snake_case)]
    #[must_use]
    pub fn Down(code: impl Into<Key>) -> Self {
        Self {
            code: code.into(),
            kind: KeyEventKind::Down,
            repeat: false,
            meta: Meta::empty(),
        }
    }

    pub fn map<T>(mut self, f: impl FnOnce(Key) -> T) -> Self
    where
        T: Into<Key>,
    {
        self.code = f(self.code).into();
        self
    }

    #[must_use]
    pub fn with(mut self, key: impl Into<Key>) -> Self {
        self.code = key.into();
        self
    }
}

impl EventLike for KeyEvent {}

impl HasMeta for KeyEvent {
    fn meta(&self) -> Meta {
        self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum KeyEventKind {
    Up,
    Down,
}

#[derive(Debug)]
#[derive(Clone, PartialEq, Eq, Default)]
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

const impl From<char> for Key {
    #[inline]
    fn from(c: char) -> Self {
        Self::Char(c)
    }
}

impl From<&str> for Key {
    #[inline]
    fn from(s: &str) -> Self {
        Self::Extended(CompactString::from_str(s).unwrap())
    }
}

const impl From<MediaKey> for Key {
    #[inline]
    fn from(m: MediaKey) -> Self {
        Self::Media(m)
    }
}

const impl From<ModifierKey> for Key {
    #[inline]
    fn from(m: ModifierKey) -> Self {
        Self::Modifier(m)
    }
}

const impl From<KeypadKey> for Key {
    #[inline]
    fn from(k: KeypadKey) -> Self {
        Self::Keypad(k)
    }
}

#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq, Default)]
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
#[derive(Clone, PartialEq, Eq)]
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
