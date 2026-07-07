use crate::events::Event;
use crate::events::{Key, KeypadKey, MediaKey, Meta, ModifierKey, Params};
use crate::events::{KeyEvent, KeyKind};
use crate::MetaEvent;

/// Legacy function-key final bytes shared by several CSI forms (arrows,
/// Home/End, F1-F4, shift+Tab, ...), including the Kitty keyboard protocol
/// extensions for them. `None` falls through to an unknown sequence.
pub fn parse_legacy_key(cmd: u8, pa: Params) -> Option<Event> {
    let mut k = match cmd {
        b'a'..=b'd' => KeyEvent::Down(arrow(cmd - b'a')).and_shift(),
        b'A'..=b'D' => KeyEvent::Down(arrow(cmd - b'A')),
        b'E' => KeyEvent::Down(Key::Begin),
        b'F' => KeyEvent::Down(Key::End),
        b'H' => KeyEvent::Down(Key::Home),
        b'P'..=b'S' => KeyEvent::Down(Key::F(1 + cmd - b'P')),
        b'Z' => KeyEvent::Down(Key::Tab).and_shift(),
        _ => return None,
    };

    let id = pa.param(0, 1).unwrap_or(1);
    let m = pa.param(1, 1).unwrap_or(1);
    if (pa.len() > 2 && !pa.0[1].subs) || id != 1 {
        return None;
    }
    if pa.len() > 1 && id == 1 && m != -1 {
        // CSI 1 ; <modifiers> <cmd>
        k.meta |= Meta::from_xterm(m - 1);
    }

    // Don't forget to handle Kitty keyboard protocol.
    Some(parse_kitty_key_ext(pa, k))
}

// ---- Kitty keyboard protocol --------------------------------------------

/// Parses a Kitty Keyboard Protocol sequence.
///
/// In `CSI u` (fixterms), this is parsed as:
///
/// ```text
/// CSI codepoint ; modifiers u
/// ```
///
/// The Kitty Keyboard Protocol extends this with optional components that
/// can be enabled progressively:
///
/// ```text
/// CSI unicode-key-code:alternate-key-codes ; modifiers:event-type ; text-as-codepoints u
/// ```
///
/// See <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>
pub fn parse_kitty_key(pa: Params) -> Event {
    // The Kitty keyboard protocol functional key mapping, including the faulty
    // C0 mappings some terminals (WezTerm & friends) produce.
    let map_kitty_key = |code: u32| -> Option<(Key, Meta)> {
        let key = match code {
            0x08 => Key::Backspace,
            0x09 => Key::Tab,
            0x0D => Key::Enter,
            0x1B => Key::Escape,
            0x7F => Key::Backspace,

            // Faulty C0 mappings.
            0x00 => return Some((Key::Space, Meta::Ctrl)),
            c @ (0x01..=0x07 | 0x0A..=0x0C | 0x0E..=0x1A) => {
                return Some((Key::Char((c as u8 + 0x60) as char), Meta::Ctrl));
            }
            c @ 0x1C..=0x1F => return Some((Key::Char((c as u8 + 0x40) as char), Meta::Ctrl)),

            57344 => Key::Escape,
            57345 => Key::Enter,
            57346 => Key::Tab,
            57347 => Key::Backspace,
            57348 => Key::Insert,
            57349 => Key::Delete,
            57350 => Key::Left,
            57351 => Key::Right,
            57352 => Key::Up,
            57353 => Key::Down,
            57354 => Key::PageUp,
            57355 => Key::PageDown,
            57356 => Key::Home,
            57357 => Key::End,
            57358 => Key::CapsLock,
            57359 => Key::ScrollLock,
            57360 => Key::NumLock,
            57361 => Key::PrintScreen,
            57362 => Key::Pause,
            57363 => Key::Menu,
            c @ 57364..=57398 => Key::F((c - 57363) as u8), // F1..=F35
            c @ 57399..=57408 => Key::Keypad(KeypadKey::Digit((c - 57399) as u8)),
            57409 => Key::Keypad(KeypadKey::Decimal),
            57410 => Key::Keypad(KeypadKey::Divide),
            57411 => Key::Keypad(KeypadKey::Multiply),
            57412 => Key::Keypad(KeypadKey::Minus),
            57413 => Key::Keypad(KeypadKey::Plus),
            57414 => Key::Keypad(KeypadKey::Enter),
            57415 => Key::Keypad(KeypadKey::Equal),
            57416 => Key::Keypad(KeypadKey::Comma),
            57417 => Key::Keypad(KeypadKey::Left),
            57418 => Key::Keypad(KeypadKey::Right),
            57419 => Key::Keypad(KeypadKey::Up),
            57420 => Key::Keypad(KeypadKey::Down),
            57421 => Key::Keypad(KeypadKey::PageUp),
            57422 => Key::Keypad(KeypadKey::PageDown),
            57423 => Key::Keypad(KeypadKey::Home),
            57424 => Key::Keypad(KeypadKey::End),
            57425 => Key::Keypad(KeypadKey::Insert),
            57426 => Key::Keypad(KeypadKey::Delete),
            57427 => Key::Keypad(KeypadKey::Begin),
            57428 => Key::Media(MediaKey::Play),
            57429 => Key::Media(MediaKey::Pause),
            57430 => Key::Media(MediaKey::PlayPause),
            57431 => Key::Media(MediaKey::Reverse),
            57432 => Key::Media(MediaKey::Stop),
            57433 => Key::Media(MediaKey::FastForward),
            57434 => Key::Media(MediaKey::Rewind),
            57435 => Key::Media(MediaKey::TrackNext),
            57436 => Key::Media(MediaKey::TrackPrevious),
            57437 => Key::Media(MediaKey::Record),
            57438 => Key::Media(MediaKey::LowerVolume),
            57439 => Key::Media(MediaKey::RaiseVolume),
            57440 => Key::Media(MediaKey::MuteVolume),
            57441 => Key::Modifier(ModifierKey::LeftShift),
            57442 => Key::Modifier(ModifierKey::LeftCtrl),
            57443 => Key::Modifier(ModifierKey::LeftAlt),
            57444 => Key::Modifier(ModifierKey::LeftSuper),
            57445 => Key::Modifier(ModifierKey::LeftHyper),
            57446 => Key::Modifier(ModifierKey::LeftMeta),
            57447 => Key::Modifier(ModifierKey::RightShift),
            57448 => Key::Modifier(ModifierKey::RightCtrl),
            57449 => Key::Modifier(ModifierKey::RightAlt),
            57450 => Key::Modifier(ModifierKey::RightSuper),
            57451 => Key::Modifier(ModifierKey::RightHyper),
            57452 => Key::Modifier(ModifierKey::RightMeta),
            57453 => Key::Modifier(ModifierKey::IsoLevel3Shift),
            57454 => Key::Modifier(ModifierKey::IsoLevel5Shift),
            _ => return None,
        };
        Some((key, Meta::empty()))
    };

    let mut event = KeyEvent::Down(Key::Char(char::REPLACEMENT_CHARACTER));

    // Parameters are separated by ';', subparameters by ':'.
    let mut param_idx = 0;
    let mut sub_idx = 0;
    for p in pa.0 {
        // The protocol has 3 optional components.
        match (param_idx, sub_idx) {
            (0, 0) => {
                // CSI u has a default value of 1.
                let code = p.get_or(1) as u32;
                match map_kitty_key(code) {
                    Some((key, meta)) => {
                        event.code = key;
                        event.meta = meta;
                    }
                    None => {
                        event.code =
                            Key::Char(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
                    }
                }
            }
            // Shifted key (0, 1) and base key (0, 2): the alternate key
            // codes of the pressed key. KeyEvent carries no shifted/base
            // codes, so they are skipped. (The reference decoder also
            // overwrites the shifted key from the base-key subparam via a
            // fallthrough — an upstream quirk, not reproduced.)
            // @RESTORE(KeyEvent::{shifted_key,base_key}):
            #[cfg(any())]
            (0, 1) => {
                if let Some(s) = printable_char(p.get_or(1)) {
                    event.shifted_key = Some(s);
                }
            }
            #[cfg(any())]
            (0, 2) => {
                if let Some(c) = printable_char(p.get_or(1)) {
                    event.base_key = Some(c);
                }
            }
            (1, 0) => {
                let m = p.get_or(1);
                if m > 1 {
                    event.meta = Meta::from_kitty(m - 1);
                }
            }
            (1, 1) => match p.get_or(1) {
                2 => event.repeat = true,
                3 => event.kind = KeyKind::Up,
                _ => {}
            },
            // Associated text as codepoints (2, _): KeyEvent carries no
            // text, so the component is skipped.
            _ => {}
        }

        sub_idx += 1;
        if !p.subs {
            param_idx += 1;
            sub_idx = 0;
        }
    }

    Event::Key(event)
}

/// Parses the Kitty keyboard protocol extensions for non-`CSI u` sequences
/// (`CSI A`, `SS3 A`, `CSI ~`, ...).
pub fn parse_kitty_key_ext(pa: Params, mut k: KeyEvent) -> Event {
    if pa.len() > 2 // at least 3 parameters
        && pa.0[1].subs
    // the second parameter has a ':' subparameter
    {
        // The third parameter is the event type (defaults to 1).
        match pa.param(2, 1).unwrap_or(1) {
            2 => k.repeat = true,
            3 => k.kind = KeyKind::Up,
            _ => {}
        }
    }
    Event::Key(k)
}

/// XTerm modifyOtherKeys: `CSI 27 ; <modifier> ; <code> ~`
pub fn parse_xterm_modify_other_keys(pa: Params) -> Event {
    let xmod = pa.param(1, 1).unwrap_or(1);
    let xcode = pa.param(2, 1).unwrap_or(1);
    let meta = Meta::from_xterm(xmod - 1);

    let key = match xcode as u32 {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x7F => Key::Backspace,
        code => Key::Char(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)),
    };

    Event::Key(KeyEvent::Down(key).and(meta))
}

pub fn arrow(n: u8) -> Key {
    match n {
        0 => Key::Up,
        1 => Key::Down,
        2 => Key::Right,
        _ => Key::Left,
    }
}

impl Meta {
    // Kitty keyboard protocol modifier bits.
    pub fn from_kitty(bits: i32) -> Self {
        const KITTY_SHIFT: i32 = 1 << 0;
        const KITTY_ALT: i32 = 1 << 1;
        const KITTY_CTRL: i32 = 1 << 2;
        const KITTY_SUPER: i32 = 1 << 3;
        const KITTY_HYPER: i32 = 1 << 4;
        const KITTY_META: i32 = 1 << 5;
        const KITTY_CAPS_LOCK: i32 = 1 << 6;
        const KITTY_NUM_LOCK: i32 = 1 << 7;

        let mut meta = Meta::empty();
        if bits & KITTY_SHIFT != 0 {
            meta |= Meta::Shift;
        }
        if bits & KITTY_ALT != 0 {
            meta |= Meta::Alt;
        }
        if bits & KITTY_CTRL != 0 {
            meta |= Meta::Ctrl;
        }
        if bits & KITTY_SUPER != 0 {
            meta |= Meta::Super;
        }
        if bits & KITTY_HYPER != 0 {
            meta |= Meta::Hyper;
        }
        if bits & KITTY_META != 0 {
            meta |= Meta::Meta;
        }
        if bits & KITTY_CAPS_LOCK != 0 {
            meta |= Meta::CapsLock;
        }
        if bits & KITTY_NUM_LOCK != 0 {
            meta |= Meta::NumLock;
        }

        meta
    }
    /// Converts an xterm `1 + bitfield` modifier parameter (already decremented
    /// by one) into [`Meta`]. Bits: 1 shift, 2 alt, 4 ctrl, 8 meta.
    pub fn from_xterm(bits: i32) -> Meta {
        let mut meta = Meta::empty();
        if bits & 1 != 0 {
            meta |= Meta::Shift;
        }
        if bits & 2 != 0 {
            meta |= Meta::Alt;
        }
        if bits & 4 != 0 {
            meta |= Meta::Ctrl;
        }
        if bits & 8 != 0 {
            meta |= Meta::Meta;
        }
        meta
    }
}
