use crate::Control::*;
use crate::events::Event;
use crate::events::KeyEvent;
use crate::events::*;

/// Parses an SS3 sequence.
///
/// See <https://vt100.net/docs/vt220-rm/chapter4.html#S4.4.4.2>
pub fn parse_ss3(b: &[u8], _flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full SS3 sequence.
            return (0, None);
        }
        // Shortcut if this is an alt+O key.
        let c = (b[1] as char).to_ascii_lowercase();
        return (
            2,
            Some(Event::Key(
                KeyEvent::Down(Code::Char(c)).with_meta(Meta::Shift | Meta::Alt),
            )),
        );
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
        m = m * 10 + (b[i] - b'0') as u16;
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
        b'a'..=b'd' => KeyEvent::Down(arrow(gl - b'a')).with_meta(Meta::Ctrl),
        b'A'..=b'D' => KeyEvent::Down(arrow(gl - b'A')),
        b'E' => KeyEvent::Down(Code::Begin),
        b'F' => KeyEvent::Down(Code::End),
        b'H' => KeyEvent::Down(Code::Home),
        b'P'..=b'S' => KeyEvent::Down(Code::F(1 + gl - b'P')),
        b'M' => KeyEvent::Down(Code::Keypad(KeypadCode::Enter)),
        b'X' => KeyEvent::Down(Code::Keypad(KeypadCode::Equal)),
        // VT220 application keypad: j..y
        b'j' => KeyEvent::Down(Code::Keypad(KeypadCode::Multiply)),
        b'k' => KeyEvent::Down(Code::Keypad(KeypadCode::Plus)),
        b'l' => KeyEvent::Down(Code::Keypad(KeypadCode::Comma)),
        b'm' => KeyEvent::Down(Code::Keypad(KeypadCode::Minus)),
        b'n' => KeyEvent::Down(Code::Keypad(KeypadCode::Decimal)),
        b'o' => KeyEvent::Down(Code::Keypad(KeypadCode::Divide)),
        b'p'..=b'y' => KeyEvent::Down(Code::Keypad(KeypadCode::Digit(gl - b'p'))),
        _ => return (i, unknown_ss3(&b[..i])),
    };

    // Handle weird SS3 <modifier> Func.
    if m > 0 {
        k.meta |= Meta::from_xterm(m as u16 - 1);
    }

    (i, Some(Event::Key(k)))
}
