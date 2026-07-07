use crate::Params;
use crate::events::Event;
use crate::events::{Code, KeypadCode, MediaCode, Meta, ModifierCode};
use crate::events::{KeyEvent, KeyKind};

/// Legacy function-key final bytes shared by several CSI forms (arrows,
/// Home/End, F1-F4, shift+Tab, ...), including the Kitty keyboard protocol
/// extensions for them. `None` falls through to an unknown sequence.
pub fn parse_legacy_key(cmd: u8, pa: &Params) -> Option<Event> {
    let mut k = match cmd {
        b'a'..=b'd' => KeyEvent::Down(arrow(cmd - b'a')).with_meta(Meta::Shift),
        b'A'..=b'D' => KeyEvent::Down(arrow(cmd - b'A')),
        b'E' => KeyEvent::Down(Code::Begin),
        b'F' => KeyEvent::Down(Code::End),
        b'H' => KeyEvent::Down(Code::Home),
        b'P'..=b'S' => KeyEvent::Down(Code::F(1 + cmd - b'P')),
        b'Z' => KeyEvent::Down(Code::Tab).with_meta(Meta::Shift),
        _ => return None,
    };

    let id = pa.first().map_or(1, |&v| v);
    if (pa.len() > 2 && !pa[2].is_sub()) || id != 1 {
        return None;
    }
    if let Some(&m) = pa.get(1)
        && m > 0
    {
        // CSI 1 ; <modifiers> <cmd>
        k.meta |= Meta::from_xterm(m as i32 - 1);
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
pub fn parse_kitty_key(pa: &Params) -> Event {
    // The Kitty keyboard protocol functional key mapping, including the faulty
    // C0 mappings some terminals (WezTerm & friends) produce.
    let map_kitty_key = |code: u32| -> Option<(Code, Meta)> {
        let key = match code {
            0x08 => Code::Backspace,
            0x09 => Code::Tab,
            0x0D => Code::Enter,
            0x1B => Code::Escape,
            0x7F => Code::Backspace,

            // Faulty C0 mappings.
            0x00 => return Some((Code::Space, Meta::Ctrl)),
            c @ (0x01..=0x07 | 0x0A..=0x0C | 0x0E..=0x1A) => {
                return Some((Code::Char((c as u8 + 0x60) as char), Meta::Ctrl));
            }
            c @ 0x1C..=0x1F => return Some((Code::Char((c as u8 + 0x40) as char), Meta::Ctrl)),

            57344 => Code::Escape,
            57345 => Code::Enter,
            57346 => Code::Tab,
            57347 => Code::Backspace,
            57348 => Code::Insert,
            57349 => Code::Delete,
            57350 => Code::Left,
            57351 => Code::Right,
            57352 => Code::Up,
            57353 => Code::Down,
            57354 => Code::PageUp,
            57355 => Code::PageDown,
            57356 => Code::Home,
            57357 => Code::End,
            57358 => Code::CapsLock,
            57359 => Code::ScrollLock,
            57360 => Code::NumLock,
            57361 => Code::PrintScreen,
            57362 => Code::Pause,
            57363 => Code::Menu,
            c @ 57364..=57398 => Code::F((c - 57363) as u8), // F1..=F35
            c @ 57399..=57408 => Code::Keypad(KeypadCode::Digit((c - 57399) as u8)),
            57409 => Code::Keypad(KeypadCode::Decimal),
            57410 => Code::Keypad(KeypadCode::Divide),
            57411 => Code::Keypad(KeypadCode::Multiply),
            57412 => Code::Keypad(KeypadCode::Minus),
            57413 => Code::Keypad(KeypadCode::Plus),
            57414 => Code::Keypad(KeypadCode::Enter),
            57415 => Code::Keypad(KeypadCode::Equal),
            57416 => Code::Keypad(KeypadCode::Comma),
            57417 => Code::Keypad(KeypadCode::Left),
            57418 => Code::Keypad(KeypadCode::Right),
            57419 => Code::Keypad(KeypadCode::Up),
            57420 => Code::Keypad(KeypadCode::Down),
            57421 => Code::Keypad(KeypadCode::PageUp),
            57422 => Code::Keypad(KeypadCode::PageDown),
            57423 => Code::Keypad(KeypadCode::Home),
            57424 => Code::Keypad(KeypadCode::End),
            57425 => Code::Keypad(KeypadCode::Insert),
            57426 => Code::Keypad(KeypadCode::Delete),
            57427 => Code::Keypad(KeypadCode::Begin),
            57428 => Code::Media(MediaCode::Play),
            57429 => Code::Media(MediaCode::Pause),
            57430 => Code::Media(MediaCode::PlayPause),
            57431 => Code::Media(MediaCode::Reverse),
            57432 => Code::Media(MediaCode::Stop),
            57433 => Code::Media(MediaCode::FastForward),
            57434 => Code::Media(MediaCode::Rewind),
            57435 => Code::Media(MediaCode::TrackNext),
            57436 => Code::Media(MediaCode::TrackPrevious),
            57437 => Code::Media(MediaCode::Record),
            57438 => Code::Media(MediaCode::LowerVolume),
            57439 => Code::Media(MediaCode::RaiseVolume),
            57440 => Code::Media(MediaCode::MuteVolume),
            57441 => Code::Modifier(ModifierCode::LeftShift),
            57442 => Code::Modifier(ModifierCode::LeftCtrl),
            57443 => Code::Modifier(ModifierCode::LeftAlt),
            57444 => Code::Modifier(ModifierCode::LeftSuper),
            57445 => Code::Modifier(ModifierCode::LeftHyper),
            57446 => Code::Modifier(ModifierCode::LeftMeta),
            57447 => Code::Modifier(ModifierCode::RightShift),
            57448 => Code::Modifier(ModifierCode::RightCtrl),
            57449 => Code::Modifier(ModifierCode::RightAlt),
            57450 => Code::Modifier(ModifierCode::RightSuper),
            57451 => Code::Modifier(ModifierCode::RightHyper),
            57452 => Code::Modifier(ModifierCode::RightMeta),
            57453 => Code::Modifier(ModifierCode::IsoLevel3Shift),
            57454 => Code::Modifier(ModifierCode::IsoLevel5Shift),
            _ => return None,
        };
        Some((key, Meta::empty()))
    };

    let mut event = KeyEvent::Down(Code::Char(char::REPLACEMENT_CHARACTER));

    // The protocol has 3 optional components ("groups"), each with
    // `:`-separated subparameters.
    for (component, group) in pa.groups().enumerate() {
        let group = group.as_slice();
        match component {
            0 => {
                let code = group[0].value() as u32;
                match map_kitty_key(code) {
                    Some((key, meta)) => {
                        event.code = key;
                        event.meta = meta;
                    }
                    None => {
                        event.code =
                            Code::Char(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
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
                    if let Some(s) = group.get(1).and_then(|p| printable_char(p.value() as i32)) {
                        event.shifted_key = Some(s);
                    }
                    if let Some(c) = group.get(2).and_then(|p| printable_char(p.value() as i32)) {
                        event.base_key = Some(c);
                    }
                }
            }
            1 => {
                let m = group[0].value() as i32;
                if m > 1 {
                    event.meta = Meta::from_kitty(m - 1);
                }
                // The event type (defaults to a press).
                match group.get(1).map(|p| p.value()) {
                    Some(2) => event.repeat = true,
                    Some(3) => event.kind = KeyKind::Up,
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
pub fn parse_kitty_key_ext(pa: &Params, mut k: KeyEvent) -> Event {
    if pa.len() > 2 // at least 3 parameters
        && pa[2].is_sub()
    // the second parameter has a ':' subparameter
    {
        // The third parameter is the event type (defaults to a press).
        match pa[2].value() {
            2 => k.repeat = true,
            3 => k.kind = KeyKind::Up,
            _ => {}
        }
    }
    Event::Key(k)
}

/// XTerm modifyOtherKeys: `CSI 27 ; <modifier> ; <code> ~`
pub fn parse_xterm_modify_other_keys(pa: &Params) -> Event {
    // An omitted modifier (0) means unmodified, like an explicit 1.
    let xmod = pa.get(1).map_or(1, |&v| v.max(1)) as i32;
    let xcode = pa.get(2).map_or(1, |&v| v) as u32;
    let meta = Meta::from_xterm(xmod - 1);

    let key = match xcode {
        0x08 => Code::Backspace,
        0x09 => Code::Tab,
        0x0D => Code::Enter,
        0x1B => Code::Escape,
        0x7F => Code::Backspace,
        code => Code::Char(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)),
    };

    Event::Key(KeyEvent::Down(key).with_meta(meta))
}

pub fn arrow(n: u8) -> Code {
    match n {
        0 => Code::Up,
        1 => Code::Down,
        2 => Code::Right,
        _ => Code::Left,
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
