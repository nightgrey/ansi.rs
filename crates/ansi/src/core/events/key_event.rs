use crate::{EventLike, WithMeta, Meta, WithButton};
use compact_str::CompactString;
use std::fmt;
use std::fmt::{Debug, Display, Formatter};

#[derive(Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub kind: KeyEventKind,
    pub meta: Meta,
    pub repeat: bool,
}

impl KeyEvent {
    #[allow(non_snake_case)]
    #[must_use]
    pub fn Up(key: impl Into<Key>) -> Self {
        Self {
            key: key.into(),
            kind: KeyEventKind::Up,
            repeat: false,
            meta: Meta::empty(),
        }
    }

    #[allow(non_snake_case)]
    #[must_use]
    pub fn Down(key: impl Into<Key>) -> Self {
        Self {
            key: key.into(),
            kind: KeyEventKind::Down,
            repeat: false,
            meta: Meta::empty(),
        }
    }
}

impl EventLike for KeyEvent {}

impl WithMeta for KeyEvent {
    fn meta(&self) -> Meta {
        self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}
impl WithButton for KeyEvent {
    type Button = Key;
    fn button(&self) -> &Self::Button {
        &self.key
    }
    fn button_mut(&mut self) -> &mut Self::Button {
        &mut self.key
    }
}
impl Display for KeyEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // let kind = fmt::from_fn(|f| {
        //     if self.repeat {
        //         write!(f, "{}⟲", self.kind)
        //     } else {
        //         write!(f, "{}", self.kind)
        //     }
        // });

        if self.meta.is_empty() {
            write!(f, "{}", self.key)?;
        } else {
            write!(f, "{}+{}", self.meta, self.key)?;
        }

        Ok(())
    }
}
impl Debug for KeyEvent {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.kind == KeyEventKind::Up {
            return f.debug_tuple("KeyEvent::Up").field(&fmt::from_fn(|f| Display::fmt(self, f))).finish();
        }
        f.debug_tuple("KeyEvent::Down").field(&fmt::from_fn(|f| Display::fmt(self, f))).finish()
    }
}
#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum KeyEventKind {
    Up,
    Down,
}

impl Display for KeyEventKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyEventKind::Up => write!(f, "↑"),
            KeyEventKind::Down => write!(f, "↓"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
/// Represents a single keyboard or media key press.
///
/// This enum covers standard alphanumeric keys, navigation keys, function keys,
/// media controls, keypad keys, modifier keys, and special extended keys.
pub enum Key {
    #[default]
    None,

    /// A printable Unicode character. This includes letters, digits, symbols,
    /// and any other single-grapheme character that can be produced by a key press.
    Char(char),

    /// A printable grapheme cluster. This includes emoji, ligatures, and other
    /// multi-character sequences that can be represented as a single "character".
    Extended(CompactString),

    // Cursor / Navigation keys
    Left,
    Right,
    Up,
    Down,

    // Whitespace & editing keys
    Space,
    Enter,
    Backspace,
    Escape,
    Tab,
    CapsLock,

    // Function keys
    /// Function key (F1–F24). Commonly used for shortcuts in terminals and applications.
    F(u8),

    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,

    // System keys
    /// Captures the screen or active window to clipboard.
    PrintScreen,
    /// Toggles scroll‑lock behavior.
    ScrollLock,
    /// Pauses program execution.
    Pause,

    // Specialized key groups
    /// Media control key (play/pause, volume, etc.) – see [`MediaKey`].
    Media(MediaKey),
    /// Numeric keypad key (0‑9, decimal, operator) – see [`NumpadKey`].
    Keypad(NumpadKey),
    /// Modifier key (shift, control, alt, meta, etc.) – see [`ModifierKey`].
    Modifier(ModifierKey),

    // Miscellaneous
    /// The context menu key (also known as "Apps" key). Opens a context menu.
    Menu,
    /// Num Lock key – toggles the numeric keypad between number and navigation modes.
    NumLock,

    // Legacy keys
    /// "Begin" opens a new document or file.
    ///
    /// It was part of the VT220 keyboard, and is no longer used in modern day PCs.
    Begin,
    /// "Find" opens a search/find dialog.
    ///
    /// It was part of the VT220 keyboard, and is no longer used in modern day PCs.
    Find,
    /// "Select" triggers a selection of the focused item.
    ///
    /// It was part of the VT220 keyboard, and is no longer used in modern day PCs.
    Select,
}

const impl From<char> for Key {
    #[inline]
    fn from(c: char) -> Self {
        Self::Char(c)
    }
}

const impl From<CompactString> for Key {
    #[inline]
    fn from(s: CompactString) -> Self {
        Self::Extended(s)
    }
}

impl From<&str> for Key {
    #[inline]
    fn from(s: &str) -> Self {
        Self::Extended(CompactString::new(s))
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

const impl From<NumpadKey> for Key {
    #[inline]
    fn from(k: NumpadKey) -> Self {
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

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
/// A key on the numeric keypad.
pub enum NumpadKey {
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
    Shift,
    Ctrl,
    Alt,
    Super,
    Hyper,
    Meta,
    ShiftRight,
    CtrlRight,
    AltRight,
    SuperRight,
    HyperRight,
    MetaRight,
    IsoLevel3Shift,
    IsoLevel5Shift,
}

impl Display for Key {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Key::None => write!(f, ""),
            Key::Char(c) => write!(f, "{c}"),
            Key::Extended(s) => write!(f, "{s}"),
            Key::Left => write!(f, "← Left"),
            Key::Right => write!(f, "→ Right"),
            Key::Up => write!(f, "↑ Up"),
            Key::Down => write!(f, "↓ Down"),
            Key::Space => write!(f, "␣ Space"),
            Key::Enter => write!(f, "↵ Enter"),
            Key::Backspace => write!(f, "⌫ Backspace"),
            Key::Escape => write!(f, "Escape"),
            Key::Tab => write!(f, "⇥ Tab"),
            Key::CapsLock => write!(f, "⇪ CapsLock"),
            Key::F(n) => write!(f, "F{n}"),
            Key::Insert => write!(f, "⎀ Insert"),
            Key::Delete => write!(f, "⌦ Delete"),
            Key::Home => write!(f, "↖ Home"),
            Key::End => write!(f, "↘ End"),
            Key::PageUp => write!(f, "⇞ PageUp"),
            Key::PageDown => write!(f, "⇟ PageDown"),
            Key::PrintScreen => write!(f, "⎙ PrintScreen"),
            Key::ScrollLock => write!(f, "⇳ ScrollLock"),
            Key::Pause => write!(f, "⎉ Pause"),

            Key::Media(m) => Display::fmt(m, f),
            Key::Keypad(k) => Display::fmt(k, f),
            Key::Modifier(m) => Display::fmt(m, f),
            Key::Menu => write!(f, "☰ Menu"),
            Key::NumLock => write!(f, "⇭ NumLock"),

            Key::Begin => write!(f, "◁ Begin"),
            Key::Find => write!(f, "⌕ Find"),
            Key::Select => write!(f, "▣ Select"),
        }
    }
}

impl Display for MediaKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            MediaKey::None => write!(f, ""),
            MediaKey::FastForward => write!(f, "⏩ Fast forward"),
            MediaKey::LowerVolume => write!(f, "🔈 Volume down"),
            MediaKey::MuteVolume => write!(f, "🔇 Mute"),
            MediaKey::Pause => write!(f, "⏸ Pause"),
            MediaKey::Play => write!(f, "▶ Play"),
            MediaKey::PlayPause => write!(f, "⏯ Play/Pause"),
            MediaKey::RaiseVolume => write!(f, "🔊 Volume up"),
            MediaKey::Record => write!(f, "⏺ Record"),
            MediaKey::Reverse => write!(f, "⏪ Reverse"),
            MediaKey::Rewind => write!(f, "⏮ Rewind"),
            MediaKey::Stop => write!(f, "◼ Stop"),
            MediaKey::TrackNext => write!(f, "⏭ Next"),
            MediaKey::TrackPrevious => write!(f, "⏮ Previous"),
        }
    }
}

impl Display for NumpadKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            NumpadKey::Digit(n) => write!(f, "{n}"),
            NumpadKey::Enter => write!(f, "↵ Enter (Numpad)"),
            NumpadKey::Equal => write!(f, "= Equal (Numpad)"),
            NumpadKey::Multiply => write!(f, "× Multiply (Numpad)"),
            NumpadKey::Plus => write!(f, "+ Plus (Numpad)"),
            NumpadKey::Minus => write!(f, "− Minus (Numpad)"),
            NumpadKey::Decimal => write!(f, ". Decimal (Numpad)"),
            NumpadKey::Divide => write!(f, "÷ Divide (Numpad)"),
            NumpadKey::Comma => write!(f, ", Comma (Numpad)"),
            NumpadKey::Left => write!(f, "← Left (Numpad)"),
            NumpadKey::Right => write!(f, "→ Right (Numpad)"),
            NumpadKey::Up => write!(f, "↑ Up (Numpad)"),
            NumpadKey::Down => write!(f, "↓ Down (Numpad)"),
            NumpadKey::PageUp => write!(f, "⇞ PageUp (Numpad)"),
            NumpadKey::PageDown => write!(f, "⇟ PageDown (Numpad)"),
            NumpadKey::Home => write!(f, "↖ Home (Numpad)"),
            NumpadKey::End => write!(f, "↘ End (Numpad)"),
            NumpadKey::Insert => write!(f, "⎀ Insert (Numpad)"),
            NumpadKey::Delete => write!(f, "⌦ Delete (Numpad)"),
            NumpadKey::Begin => write!(f, "◁ Begin (Numpad)"),
        }
    }
}

impl Display for ModifierKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ModifierKey::Shift => write!(f, "⇧ Shift"),
            ModifierKey::Ctrl => write!(f, "⌃ Ctrl"),
            ModifierKey::Alt => write!(f, "⌥ Alt"),
            ModifierKey::Super => write!(f, "⌘ Super"),
            ModifierKey::Hyper => write!(f, "✧ Hyper"),
            ModifierKey::Meta => write!(f, "◆ Meta"),
            ModifierKey::ShiftRight => write!(f, "⇧ Shift (Right)"),
            ModifierKey::CtrlRight => write!(f, "⌃ Ctrl (Right)"),
            ModifierKey::AltRight => write!(f, "⌥ Alt (Right)"),
            ModifierKey::SuperRight => write!(f, "⌘ Super (Right)"),
            ModifierKey::HyperRight => write!(f, "✧ Hyper (Right)"),
            ModifierKey::MetaRight => write!(f, "◆ Meta (Right)"),
            ModifierKey::IsoLevel3Shift => write!(f, "⇮ ISO Level3 Shift"),
            ModifierKey::IsoLevel5Shift => write!(f, "⇯ ISO Level5 Shift"),
        }
    }
}
