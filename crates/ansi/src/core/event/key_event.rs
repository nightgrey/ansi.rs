use crate::{Event, EventLike, Meta, WithButton, WithMeta};
use compact_str::CompactString;
use std::borrow::Cow;
use std::fmt;
use std::fmt::{Debug, Display, Formatter};
/// Whether a key was released or pressed.
#[derive(Debug, Copy)]
#[derive_const(Clone, PartialEq, Eq)]
pub enum KeyEventKind {
    /// The key was released.
    Up,
    /// The key was pressed.
    Down,
}

const impl KeyEventKind {
    /// A short, human-readable name for this kind.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            KeyEventKind::Up => Cow::Borrowed("Up"),
            KeyEventKind::Down => Cow::Borrowed("Down"),
        }
    }

    /// An icon for this kind.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            KeyEventKind::Up => Some(Cow::Borrowed("↑")),
            KeyEventKind::Down => Some(Cow::Borrowed("↓")),
        }
    }
}

impl Display for KeyEventKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            KeyEventKind::Up => write!(f, "Keyup"),
            KeyEventKind::Down => write!(f, "Keydown"),
        }
    }
}
/// A keyboard event: a key press or release.
#[derive(Clone, PartialEq, Eq)]
pub struct KeyEvent {
    /// The key that was pressed or released.
    pub key: Key,
    /// Whether the key went down or up.
    pub kind: KeyEventKind,
    /// Modifier and lock state at the time of the event.
    pub meta: Meta,
    /// `true` if this is an auto-repeat of a held key.
    pub repeat: bool,
}

impl KeyEvent {
    /// A key-release event for `key`.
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

    /// A key-press event for `key`.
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

    /// true if the key was pressed.
    #[inline]
    pub fn is_down(&self) -> bool {
        self.kind == KeyEventKind::Down
    }

    /// true if the key was released.
    #[inline]
    pub fn is_up(&self) -> bool {
        self.kind == KeyEventKind::Up
    }

    /// The key's label.
    pub fn label(&self) -> Cow<'_, str> {
        self.key.label()
    }

    /// The key's icon, if any.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        self.key.icon()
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
        if !self.meta.is_empty() {
            write!(f, "{}+{}", self.meta, self.key.label())
        } else {
            write!(f, "{}", self.key.label())
        }
    }
}
impl Debug for KeyEvent {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.kind {
            KeyEventKind::Up => f
                .debug_tuple("KeyEvent::Up")
                .field(&fmt::from_fn(|f| Display::fmt(self, f)))
                .finish(),
            KeyEventKind::Down => f
                .debug_tuple("KeyEvent::Down")
                .field(&fmt::from_fn(|f| Display::fmt(self, f)))
                .finish(),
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

impl Key {
    /// Maps a Unicode code point to the matching key, into a [`Key::Char`] (`U+FFFD` for non-characters).
    pub const fn from_u32(code: u32) -> Self {
        match char::from_u32(code) {
            Some(' ') => Key::Space,
            Some(c) => Key::Char(c),
            None => Key::Char(char::REPLACEMENT_CHARACTER),
        }
    }
    /// A short, human-readable name for this key.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            Key::None => Cow::Borrowed("None"),
            Key::Char(c) => Cow::Owned(c.encode_utf8(&mut [0; 4]).to_uppercase()),
            Key::Extended(s) => Cow::Borrowed(s.as_str()),
            Key::Left => Cow::Borrowed("Left"),
            Key::Right => Cow::Borrowed("Right"),
            Key::Up => Cow::Borrowed("Up"),
            Key::Down => Cow::Borrowed("Down"),
            Key::Space => Cow::Borrowed("Space"),
            Key::Enter => Cow::Borrowed("Enter"),
            Key::Backspace => Cow::Borrowed("Backspace"),
            Key::Escape => Cow::Borrowed("Escape"),
            Key::Tab => Cow::Borrowed("Tab"),
            Key::CapsLock => Cow::Borrowed("CapsLock"),
            Key::F(n) => Cow::Owned(format!("F{n}")),
            Key::Insert => Cow::Borrowed("Insert"),
            Key::Delete => Cow::Borrowed("Delete"),
            Key::Home => Cow::Borrowed("Home"),
            Key::End => Cow::Borrowed("End"),
            Key::PageUp => Cow::Borrowed("PageUp"),
            Key::PageDown => Cow::Borrowed("PageDown"),
            Key::PrintScreen => Cow::Borrowed("PrintScreen"),
            Key::ScrollLock => Cow::Borrowed("ScrollLock"),
            Key::Pause => Cow::Borrowed("Pause"),
            Key::Media(m) => m.label(),
            Key::Keypad(k) => k.label(),
            Key::Modifier(m) => m.label(),
            Key::Menu => Cow::Borrowed("Menu"),
            Key::NumLock => Cow::Borrowed("NumLock"),
            Key::Begin => Cow::Borrowed("Begin"),
            Key::Find => Cow::Borrowed("Find"),
            Key::Select => Cow::Borrowed("Select"),
        }
    }
    /// An icon for this key, if any.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            Key::None => None,
            Key::Char(_c) => None,
            Key::Extended(_s) => None,
            Key::Left => Some(Cow::Borrowed("←")),
            Key::Right => Some(Cow::Borrowed("→")),
            Key::Up => Some(Cow::Borrowed("↑")),
            Key::Down => Some(Cow::Borrowed("↓")),
            Key::Space => Some(Cow::Borrowed("␣")),
            Key::Enter => Some(Cow::Borrowed("↵")),
            Key::Backspace => Some(Cow::Borrowed("⌫")),
            Key::Escape => Some(Cow::Borrowed("Esc")),
            Key::Tab => Some(Cow::Borrowed("⇥")),
            Key::CapsLock => Some(Cow::Borrowed("⇪")),
            Key::F(n) => Some(Cow::Owned(format!("F{n}"))),
            Key::Insert => Some(Cow::Borrowed("⎀")),
            Key::Delete => Some(Cow::Borrowed("⌦")),
            Key::Home => Some(Cow::Borrowed("↖")),
            Key::End => Some(Cow::Borrowed("↘")),
            Key::PageUp => Some(Cow::Borrowed("⇞")),
            Key::PageDown => Some(Cow::Borrowed("⇟")),
            Key::PrintScreen => Some(Cow::Borrowed("⎙")),
            Key::ScrollLock => Some(Cow::Borrowed("⇳")),
            Key::Pause => Some(Cow::Borrowed("⎉")),
            Key::Media(m) => m.icon(),
            Key::Keypad(k) => k.icon(),
            Key::Modifier(m) => m.icon(),
            Key::Menu => Some(Cow::Borrowed("☰")),
            Key::NumLock => Some(Cow::Borrowed("⇭")),
            Key::Begin => Some(Cow::Borrowed("◁")),
            Key::Find => Some(Cow::Borrowed("⌕")),
            Key::Select => Some(Cow::Borrowed("▣")),
        }
    }
}

const impl From<u32> for Key {
    fn from(value: u32) -> Self {
        Self::from_u32(value)
    }
}

const impl From<char> for Key {
    fn from(value: char) -> Self {
        Self::from_u32(value as u32)
    }
}

const impl From<u8> for Key {
    #[inline]
    fn from(n: u8) -> Self {
        Self::F(n)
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

impl From<Key> for Event {
    #[inline]
    fn from(value: Key) -> Self {
        Event::Key(KeyEvent::Down(value))
    }
}
/// A media control key (play/pause, volume, track control, ...).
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

impl MediaKey {
    /// A short, human-readable name for this key.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            MediaKey::None => Cow::Borrowed("None"),
            MediaKey::FastForward => Cow::Borrowed("Fast forward"),
            MediaKey::LowerVolume => Cow::Borrowed("Volume down"),
            MediaKey::MuteVolume => Cow::Borrowed("Mute"),
            MediaKey::Pause => Cow::Borrowed("Pause"),
            MediaKey::Play => Cow::Borrowed("Play"),
            MediaKey::PlayPause => Cow::Borrowed("Play/Pause"),
            MediaKey::RaiseVolume => Cow::Borrowed("Volume up"),
            MediaKey::Record => Cow::Borrowed("Record"),
            MediaKey::Reverse => Cow::Borrowed("Reverse"),
            MediaKey::Rewind => Cow::Borrowed("Rewind"),
            MediaKey::Stop => Cow::Borrowed("Stop"),
            MediaKey::TrackNext => Cow::Borrowed("Next"),
            MediaKey::TrackPrevious => Cow::Borrowed("Previous"),
        }
    }

    /// An icon for this key, if any.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            MediaKey::None => Some(Cow::Borrowed("")),
            MediaKey::FastForward => Some(Cow::Borrowed("⏩")),
            MediaKey::LowerVolume => Some(Cow::Borrowed("🔈")),
            MediaKey::MuteVolume => Some(Cow::Borrowed("🔇")),
            MediaKey::Pause => Some(Cow::Borrowed("⏸")),
            MediaKey::Play => Some(Cow::Borrowed("▶")),
            MediaKey::PlayPause => Some(Cow::Borrowed("⏯")),
            MediaKey::RaiseVolume => Some(Cow::Borrowed("🔊")),
            MediaKey::Record => Some(Cow::Borrowed("⏺")),
            MediaKey::Reverse => Some(Cow::Borrowed("⏪")),
            MediaKey::Rewind => Some(Cow::Borrowed("⏮")),
            MediaKey::Stop => Some(Cow::Borrowed("◼")),
            MediaKey::TrackNext => Some(Cow::Borrowed("⏭")),
            MediaKey::TrackPrevious => Some(Cow::Borrowed("⏮")),
        }
    }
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

impl NumpadKey {
    /// A short, human-readable name for this key.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            NumpadKey::Digit(n) => Cow::Owned(format!("{n}")),
            NumpadKey::Enter => Cow::Borrowed("Enter"),
            NumpadKey::Equal => Cow::Borrowed("Equal"),
            NumpadKey::Multiply => Cow::Borrowed("Multiply"),
            NumpadKey::Plus => Cow::Borrowed("Plus"),
            NumpadKey::Minus => Cow::Borrowed("Minus"),
            NumpadKey::Decimal => Cow::Borrowed("Decimal"),
            NumpadKey::Divide => Cow::Borrowed("Divide"),
            NumpadKey::Comma => Cow::Borrowed("Comma"),
            NumpadKey::Left => Cow::Borrowed("Left"),
            NumpadKey::Right => Cow::Borrowed("Right"),
            NumpadKey::Up => Cow::Borrowed("Up"),
            NumpadKey::Down => Cow::Borrowed("Down"),
            NumpadKey::PageUp => Cow::Borrowed("PageUp"),
            NumpadKey::PageDown => Cow::Borrowed("PageDown"),
            NumpadKey::Home => Cow::Borrowed("Home"),
            NumpadKey::End => Cow::Borrowed("End"),
            NumpadKey::Insert => Cow::Borrowed("Insert"),
            NumpadKey::Delete => Cow::Borrowed("Delete"),
            NumpadKey::Begin => Cow::Borrowed("Begin"),
        }
    }

    /// An icon for this key, if any.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            NumpadKey::Digit(_n) => None,
            NumpadKey::Enter => Some(Cow::Borrowed("↵")),
            NumpadKey::Equal => Some(Cow::Borrowed("=")),
            NumpadKey::Multiply => Some(Cow::Borrowed("×")),
            NumpadKey::Plus => Some(Cow::Borrowed("+")),
            NumpadKey::Minus => Some(Cow::Borrowed("−")),
            NumpadKey::Decimal => Some(Cow::Borrowed(".")),
            NumpadKey::Divide => Some(Cow::Borrowed("÷")),
            NumpadKey::Comma => Some(Cow::Borrowed(",")),
            NumpadKey::Left => Some(Cow::Borrowed("←")),
            NumpadKey::Right => Some(Cow::Borrowed("→")),
            NumpadKey::Up => Some(Cow::Borrowed("↑")),
            NumpadKey::Down => Some(Cow::Borrowed("↓")),
            NumpadKey::PageUp => Some(Cow::Borrowed("⇞")),
            NumpadKey::PageDown => Some(Cow::Borrowed("⇟")),
            NumpadKey::Home => Some(Cow::Borrowed("↖")),
            NumpadKey::End => Some(Cow::Borrowed("↘")),
            NumpadKey::Insert => Some(Cow::Borrowed("⎀")),
            NumpadKey::Delete => Some(Cow::Borrowed("⌦")),
            NumpadKey::Begin => Some(Cow::Borrowed("◁")),
        }
    }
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

impl ModifierKey {
    /// A short, human-readable name for this key.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            ModifierKey::Shift => Cow::Borrowed("Shift"),
            ModifierKey::Ctrl => Cow::Borrowed("Ctrl"),
            ModifierKey::Alt => Cow::Borrowed("Alt"),
            ModifierKey::Super => Cow::Borrowed("Super"),
            ModifierKey::Hyper => Cow::Borrowed("Hyper"),
            ModifierKey::Meta => Cow::Borrowed("Meta"),
            ModifierKey::ShiftRight => Cow::Borrowed("Shift (Right)"),
            ModifierKey::CtrlRight => Cow::Borrowed("Ctrl (Right)"),
            ModifierKey::AltRight => Cow::Borrowed("Alt (Right)"),
            ModifierKey::SuperRight => Cow::Borrowed("Super (Right)"),
            ModifierKey::HyperRight => Cow::Borrowed("Hyper (Right)"),
            ModifierKey::MetaRight => Cow::Borrowed("Meta (Right)"),
            ModifierKey::IsoLevel3Shift => Cow::Borrowed("ISO Level3 Shift"),
            ModifierKey::IsoLevel5Shift => Cow::Borrowed("ISO Level5 Shift"),
        }
    }
    /// An icon for this key, if any.
    pub fn icon(&self) -> Option<Cow<'_, str>> {
        match self {
            ModifierKey::Shift => Some(Cow::Borrowed("⇧")),
            ModifierKey::Ctrl => Some(Cow::Borrowed("⌃")),
            ModifierKey::Alt => Some(Cow::Borrowed("⌥")),
            ModifierKey::Super => Some(Cow::Borrowed("⌘")),
            ModifierKey::Hyper => Some(Cow::Borrowed("✧")),
            ModifierKey::Meta => Some(Cow::Borrowed("◆")),
            ModifierKey::ShiftRight => Some(Cow::Borrowed("⇧")),
            ModifierKey::CtrlRight => Some(Cow::Borrowed("⌃")),
            ModifierKey::AltRight => Some(Cow::Borrowed("⌥")),
            ModifierKey::SuperRight => Some(Cow::Borrowed("⌘")),
            ModifierKey::HyperRight => Some(Cow::Borrowed("✧")),
            ModifierKey::MetaRight => Some(Cow::Borrowed("◆")),
            ModifierKey::IsoLevel3Shift => Some(Cow::Borrowed("⇮")),
            ModifierKey::IsoLevel5Shift => Some(Cow::Borrowed("⇯")),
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
