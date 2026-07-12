use crate::Control::{SS3, ESC};
use crate::decoder::{DecoderFlags, parse_maybe_alt, unknown, arrow, unknown_ss3};
use crate::events::{Event, MetaEvent, KeyEvent, Key, Meta, KeypadKey};

/// Parses an SS3 sequence.
///
/// See <https://vt100.net/docs/vt220-rm/chapter4.html#S4.4.4.2>
pub fn parse_ss3(b: &[u8], _flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if let Some(is_alt) = parse_maybe_alt(b, more) {
        return if is_alt {
            (
                2,
                Some(Event::Key(
                    KeyEvent::Down(Key::Char((b[1] as char).to_ascii_lowercase()))
                        .and(Meta::Shift | Meta::Alt),
                )),
            )
        } else {
            (0, None)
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
            return (0, None);
        }
        return (i, unknown(&b[..i]));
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
        b'M' => KeyEvent::Down(Key::Keypad(KeypadKey::Enter)),
        b'X' => KeyEvent::Down(Key::Keypad(KeypadKey::Equal)),
        // VT220 application keypad: j..y
        b'j' => KeyEvent::Down(Key::Keypad(KeypadKey::Multiply)),
        b'k' => KeyEvent::Down(Key::Keypad(KeypadKey::Plus)),
        b'l' => KeyEvent::Down(Key::Keypad(KeypadKey::Comma)),
        b'm' => KeyEvent::Down(Key::Keypad(KeypadKey::Minus)),
        b'n' => KeyEvent::Down(Key::Keypad(KeypadKey::Decimal)),
        b'o' => KeyEvent::Down(Key::Keypad(KeypadKey::Divide)),
        b'p'..=b'y' => KeyEvent::Down(Key::Keypad(KeypadKey::Digit(gl - b'p'))),
        _ => return (i, unknown_ss3(&b[..i])),
    };

    // Handle weird SS3 <modifier> Func.
    if m > 0 {
        k.meta |= Meta::from_xterm(m - 1);
    }

    (i, Some(Event::Key(k)))
}
