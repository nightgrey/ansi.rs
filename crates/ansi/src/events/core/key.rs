use compact_str::CompactString;
use utils::const_bitflags;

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
