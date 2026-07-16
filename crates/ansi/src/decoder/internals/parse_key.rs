use crate::Control::ESC;
use crate::events::{Event, HasMeta, KeyEvent, Key, Meta, KeypadKey, MediaKey, ModifierKey, KeyEventKind};
use crate::parameterized::NestedParameters;
use crate::Params;

pub fn parse_alt(b: &[u8], more: bool) -> Option<bool> {
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full CSI sequence.
            return Some(false);
        }
        // Shortcut if this is an alt+[ key.
        Some(true)
    } else {
        None
    }
}

/// Legacy function-key final bytes shared by several CSI forms (arrows,
/// Home/End, F1-F4, shift+Tab, ...), including the Kitty keyboard protocol
/// extensions for them. `None` falls through to an unknown sequence.
pub fn parse_legacy_key(final_byte: u8, params: Params) -> Option<Event> {
    let mut k = match final_byte {
        b'a'..=b'd' => KeyEvent::Down(arrow(final_byte - b'a')).and_shift(),
        b'A'..=b'D' => KeyEvent::Down(arrow(final_byte - b'A')),
        b'E' => KeyEvent::Down(Key::Begin),
        b'F' => KeyEvent::Down(Key::End),
        b'H' => KeyEvent::Down(Key::Home),
        b'P'..=b'S' => KeyEvent::Down(Key::F(1 + final_byte - b'P')),
        b'Z' => KeyEvent::Down(Key::Tab).and_shift(),
        _ => return None,
    };

    let id = params.main_or(0, 1);
    // More than two `;`-separated main parameters is malformed (the Kitty
    // keyboard extension's event type rides as a `:`-subparameter of the
    // second, so it never grows the group count).
    if params.count() > 2 || id != 1 {
        return None;
    }
    if params.count() > 1 {
        // CSI 1 ; <modifiers> <cmd>
        k.meta |= Meta::from_xterm(params.main_or(1, 1) - 1);
    }

    // Don't forget to handle Kitty keyboard protocol.
    Some(parse_kitty_key_ext(params, k))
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

    // The protocol has 3 optional components ("groups"), each with
    // `:`-separated subparameters.
    for (component, group) in pa.param_groups().enumerate() {
        match component {
            0 => {
                // CSI u has a default value of 1.
                let code = u32::from(group.first().map_or(1, |p| p.get_or(1)));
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

                // Shifted key (group[1]) and base key (group[2]): the
                // alternate key codes of the pressed key. KeyEvent carries
                // no shifted/base codes, so they are skipped. (The
                // reference decoder also overwrites the shifted key from
                // the base-key subparam via a fallthrough — an upstream
                // quirk, not reproduced.)
                // @RESTORE(KeyEvent::{shifted_key,base_key}):
                #[cfg(any())]
                {
                    if let Some(s) = group.get(1).and_then(|p| printable_char(p.get_or(1))) {
                        event.shifted_key = Some(s);
                    }
                    if let Some(c) = group.get(2).and_then(|p| printable_char(p.get_or(1))) {
                        event.base_key = Some(c);
                    }
                }
            }
            1 => {
                let m = group.first().map_or(1, |p| p.get_or(1));
                if m > 1 {
                    event.meta = Meta::from_kitty(m - 1);
                }
                // The event type (defaults to a press).
                match group.get(1).map(|p| p.get_or(1)) {
                    Some(2) => event.repeat = true,
                    Some(3) => event.kind = KeyEventKind::Up,
                    _ => {}
                }
            }
            // Associated text as codepoints (component 2): KeyEvent
            // carries no text, so the component is skipped.
            _ => {}
        }
    }

    Event::Key(event)
}

/// Parses the Kitty keyboard protocol extensions for non-`CSI u` sequences
/// (`CSI A`, `SS3 A`, `CSI ~`, ...).
pub fn parse_kitty_key_ext(pa: Params, mut k: KeyEvent) -> Event {
    // The second main parameter carries `:`-subparameters when the Kitty
    // keyboard extensions are active; its second value is the event type
    // (defaults to 1).
    if pa.has_subs(1) {
        match pa.sub_or(1, 1, 1) {
            2 => k.repeat = true,
            3 => k.kind = KeyEventKind::Up,
            _ => {}
        }
    }
    Event::Key(k)
}

/// `XTerm` modifyOtherKeys: `CSI 27 ; <modifier> ; <code> ~`
pub fn parse_xterm_modify_other_keys(pa: Params) -> Event {
    let xmod = pa.main_or(1, 1);
    let xcode = pa.main_or(2, 1);
    let meta = Meta::from_xterm(xmod - 1);

    let key = match u32::from(xcode) {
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
    #[must_use]
    pub fn from_kitty(bits: u16) -> Self {
        const KITTY_SHIFT: u16 = 1 << 0;
        const KITTY_ALT: u16 = 1 << 1;
        const KITTY_CTRL: u16 = 1 << 2;
        const KITTY_SUPER: u16 = 1 << 3;
        const KITTY_HYPER: u16 = 1 << 4;
        const KITTY_META: u16 = 1 << 5;
        const KITTY_CAPS_LOCK: u16 = 1 << 6;
        const KITTY_NUM_LOCK: u16 = 1 << 7;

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
    #[must_use]
    pub fn from_xterm(bits: u16) -> Meta {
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
