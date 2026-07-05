use crate::Control::*;
use crate::events::Event;
use crate::events::KeyEvent;
use crate::events::*;

/// Parses a control sequence terminated by an ST character. The 7-bit ST
/// is spelled `ESC \`.
pub fn parse_st_terminated(
    intro8: u8,
    intro7: u8,
    parse_data: Option<&dyn Fn(&[u8]) -> Option<Event>>,
    b: &[u8],
    _flags: DecoderFlags,
    more: bool,
) -> (usize, Option<Event>) {
    let default_key = |b: &[u8]| -> (usize, Option<Event>) {
        match intro8 {
            SOS => {
                let c = (b[1] as char).to_ascii_lowercase();
                (
                    2,
                    Some(Event::Key(
                        KeyEvent::Down(Code::Char(c)).with_meta(Meta::Shift | Meta::Alt),
                    )),
                )
            }
            PM | APC => (
                2,
                Some(Event::Key(
                    KeyEvent::Down(Code::Char(b[1] as char)).with_meta(Meta::Alt),
                )),
            ),
            _ => (0, None),
        }
    };

    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full sequence.
            return (0, None);
        }
        return default_key(b);
    }

    let mut i = 0;
    if b[i] == intro8 || b[i] == ESC {
        i += 1;
    }
    if i < b.len() && b[i - 1] == ESC && b[i] == intro7 {
        i += 1;
    }

    // Scan the sequence data.
    let start = i;
    while i < b.len() && !matches!(b[i], ESC | ST | CAN | SUB) {
        i += 1;
    }

    if i >= b.len() {
        if more {
            // Truncated: the terminator may still arrive.
            return (0, None);
        }
        return (i, unknown(&b[..i]));
    }

    let end = i; // end of the sequence data
    i += 1;

    // Check the 7-bit ST (string terminator) character.
    match b[i - 1] {
        CAN | SUB => return (i, ignored(&b[..i])),
        ESC => {
            if more && i >= b.len() {
                // Truncated: the `\` of a 7-bit ST may still arrive.
                return (0, None);
            }
            if i >= b.len() || b[i] != b'\\' {
                if start == end {
                    return default_key(b);
                }

                // No valid ST terminator: this is a cancelled sequence
                // and should be ignored.
                return (i, ignored(&b[..i]));
            }
            i += 1;
        }
        _ => {}
    }

    if let Some(parse_data) = parse_data
        && let Some(event) = parse_data(&b[start..end])
    {
        return (i, Some(event));
    }

    (i, unknown(&b[..i]))
}
