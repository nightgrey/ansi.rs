use crate::decoder::core::{arrow, parse_alt, parse_xterm_meta, unknown, unknown_ss3};
use crate::event::{Event, Key, KeyEvent, Meta, NumpadKey, WithMeta};
use crate::{DecoderEncoding, control::*};
use utils::Incremental;

/// Parses an SS3 sequence.
///
/// See <https://vt100.net/docs/vt220-rm/chapter4.html#S4.4.4.2>
pub fn parse_ss3(b: &[u8], _flags: DecoderEncoding, more: bool) -> Incremental<Event> {
    if let Some(is_alt) = parse_alt(b, more) {
        return if is_alt {
            Incremental::Some(
                Event::Key(
                    KeyEvent::Down(Key::Char((b[1] as char).to_ascii_lowercase()))
                        .and(Meta::Shift | Meta::Alt),
                ),
                2,
            )
        } else {
            Incremental::None(0)
        };
    }

    let mut i = 0;
    if b[i] == SS3 || b[i] == ESC {
        i += 1;
    }
    if i < b.len() && b[i - 1] == ESC && b[i] == b'O' {
        i += 1;
    }

    // Scan numbers from 0-9.
    let mut m = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        m = m * 10 + u16::from(b[i] - b'0');
        i += 1;
    }

    // Scan a GL character: a single byte in the range 0x21..=0x7E.
    // See <https://vt100.net/docs/vt220-rm/chapter2.html#S2.3.2>
    if i >= b.len() || !(0x21..=0x7E).contains(&b[i]) {
        if more && i >= b.len() {
            // Truncated: the GL byte may still arrive.
            return Incremental::None(0);
        }
        return Incremental::Some(unknown(&b[..i]), i);
    }

    let gl = b[i];
    i += 1;

    let mut k = match gl {
        b'a'..=b'd' => KeyEvent::Down(arrow(gl - b'a')).and(Meta::Ctrl),
        b'A'..=b'D' => KeyEvent::Down(arrow(gl - b'A')),
        b'E' => KeyEvent::Down(Key::Begin),
        b'F' => KeyEvent::Down(Key::End),
        b'H' => KeyEvent::Down(Key::Home),
        b'P'..=b'S' => KeyEvent::Down(Key::F(1 + gl - b'P')),
        b'M' => KeyEvent::Down(Key::Keypad(NumpadKey::Enter)),
        b'X' => KeyEvent::Down(Key::Keypad(NumpadKey::Equal)),
        // VT220 application keypad: j..y
        b'j' => KeyEvent::Down(Key::Keypad(NumpadKey::Multiply)),
        b'k' => KeyEvent::Down(Key::Keypad(NumpadKey::Plus)),
        b'l' => KeyEvent::Down(Key::Keypad(NumpadKey::Comma)),
        b'm' => KeyEvent::Down(Key::Keypad(NumpadKey::Minus)),
        b'n' => KeyEvent::Down(Key::Keypad(NumpadKey::Decimal)),
        b'o' => KeyEvent::Down(Key::Keypad(NumpadKey::Divide)),
        b'p'..=b'y' => KeyEvent::Down(Key::Keypad(NumpadKey::Digit(gl - b'p'))),
        _ => return Incremental::Some(unknown_ss3(&b[..i]), i),
    };

    // Handle weird SS3 <modifier> Func.
    if m > 0 {
        k.meta |= parse_xterm_meta(m - 1);
    }

    Incremental::Some(Event::Key(k), i)
}
