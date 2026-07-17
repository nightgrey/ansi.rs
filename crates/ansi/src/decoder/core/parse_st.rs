use crate::Control::{APC, CAN, ESC, PM, SOS, ST, SUB};
use crate::decoder::{canceled_aborted, parse_alt, unknown};
use crate::events::{Event, WithMeta, Key, KeyEvent, Meta};
use utils::Incremental;

/// Parses a control sequence terminated by an ST character. The 7-bit ST
/// is spelled `ESC \`.
pub fn parse_st_terminated(
    bytes: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    and_then: Option<&dyn Fn(&[u8]) -> Option<Event>>,
    more: bool,
) -> Incremental<Event> {
    let default_key = || -> Incremental<Event> {
        match intro_8bit {
            SOS => {
                let c = (bytes[1] as char).to_ascii_lowercase();
                Incremental::Ok(
                    Event::Key(KeyEvent::Down(Key::Char(c)).and(Meta::Shift | Meta::Alt)),
                    2,
                )
            }
            PM | APC => Incremental::Ok(
                Event::Key(KeyEvent::Down(Key::Char(bytes[1] as char)).and(Meta::Alt)),
                2,
            ),
            _ => Incremental::Advance(0),
        }
    };

    if let Some(is_alt) = parse_alt(bytes, more) {
        return if is_alt {
            default_key()
        } else {
            Incremental::Advance(0)
        };
    }

    if bytes.len() == 2 && bytes[0] == ESC {
        if more {
            // More input may turn this into a full sequence.
            return Incremental::Advance(0);
        }
        return default_key();
    }

    let mut i = 0;
    if bytes[i] == intro_8bit || bytes[i] == ESC {
        i += 1;
    }
    if i < bytes.len() && bytes[i - 1] == ESC && bytes[i] == intro_7bit {
        i += 1;
    }

    // Scan the sequence data.
    let start = i;
    while i < bytes.len() && !matches!(bytes[i], ESC | ST | CAN | SUB) {
        i += 1;
    }

    if i >= bytes.len() {
        if more {
            // Truncated: the terminator may still arrive.
            return Incremental::Advance(0);
        }
        return Incremental::Ok(unknown(&bytes[..i]), i);
    }

    let end = i; // end of the sequence data
    i += 1;

    // Check the 7-bit ST (string terminator) character.
    match bytes[i - 1] {
        CAN | SUB => return Incremental::Ok(canceled_aborted(&bytes[..i]), i),
        ESC => {
            if more && i >= bytes.len() {
                // Truncated: the `\` of a 7-bit ST may still arrive.
                return Incremental::Advance(0);
            }
            if i >= bytes.len() || bytes[i] != b'\\' {
                if start == end {
                    return default_key();
                }

                // No valid ST terminator: this is a cancelled sequence
                // and should be ignored.
                return Incremental::Ok(canceled_aborted(&bytes[..i]), i);
            }
            i += 1;
        }
        _ => {}
    }

    if let Some(this_f) = and_then
        && let Some(event) = this_f(&bytes[start..end])
    {
        return Incremental::Ok(event, i);
    }

    Incremental::Ok(unknown(&bytes[..i]), i)
}
