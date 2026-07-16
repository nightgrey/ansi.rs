use crate::Control::{ESC, PM, SOS, SS3, DCS, CSI, OSC, APC, US, DEL};
use crate::decoder::{DecoderFlags, parse_ss3, parse_dcs, parse_csi, parse_osc, parse_apc, parse_st_terminated, parse_control, parse_utf8};
use crate::events::{Event, KeyEvent, Key, KeyEventKind, HasMeta, Meta};

/// Contract: on non-empty input, `(0, None)` means the buffer ends
/// mid-sequence and is only ever returned when `more` is true; every
/// other return consumes at least one byte.
pub fn decode_impl(buf: &[u8], flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if buf.is_empty() {
        return (0, None);
    }

    match buf[0] {
        ESC => {
            if buf.len() == 1 {
                if more {
                    // More input may turn this into an escape sequence
                    // or an alt-chord.
                    return (0, None);
                }
                // Escape key
                return (1, Some(Event::Key(KeyEvent::Down(Key::Escape))));
            }

            match buf[1] {
                b'O' => parse_ss3(buf, flags, more), // Esc-prefixed SS3
                b'P' => parse_dcs(buf, flags, more), // Esc-prefixed DCS
                b'[' => parse_csi(buf, flags, more), // Esc-prefixed CSI
                b']' => parse_osc(buf, flags, more), // Esc-prefixed OSC
                b'_' => parse_apc(buf, flags, more), // Esc-prefixed APC
                b'^' => parse_st_terminated(buf, PM, b'^', None, more),
                b'X' => parse_st_terminated(buf, SOS, b'X', None, more),
                _ => {
                    let (n, event) = decode_impl(&buf[1..], flags, more);
                    if n == 0 && event.is_none() {
                        // The alt-prefixed tail is itself incomplete.
                        return (0, None);
                    }
                    if let Some(Event::Key(mut key_event)) = event
                        && key_event.kind == KeyEventKind::Down
                    {
                        key_event.meta |= Meta::Alt;
                        return (n + 1, Some(Event::Key(key_event)));
                    }

                    // Not a key sequence, nor an alt modified key
                    // sequence. In that case, just report a single escape
                    // key.
                    (1, Some(Event::Key(KeyEvent::Down(Key::Escape))))
                }
            }
        }
        SS3 => parse_ss3(buf, flags, more),
        DCS => parse_dcs(buf, flags, more),
        CSI => parse_csi(buf, flags, more),
        OSC => parse_osc(buf, flags, more),
        APC => parse_apc(buf, flags, more),
        PM => parse_st_terminated(buf, crate::Control::PM, b'^', None, more),
        SOS => parse_st_terminated(buf, crate::Control::SOS, b'X', None, more),
        b => {
            if b <= US || b == DEL || b == b' ' {
                (1, Some(parse_control(b, flags)))
            } else if (0x80..=0x9F).contains(&b) {
                // C1 control code. UTF-8 never starts with a C1 control
                // code; encode these as Ctrl+Alt+<code - 0x40>.
                let key = Key::Char((b - 0x40) as char);
                (
                    1,
                    Some(Event::Key(KeyEvent::Down(key).and(Meta::Ctrl | Meta::Alt))),
                )
            } else {
                parse_utf8(buf, flags, more)
            }
        }
    }
}
