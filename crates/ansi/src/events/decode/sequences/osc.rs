use crate::Control::*;
use crate::events::Event;
use crate::events::KeyEvent;
use crate::events::*;

pub fn parse_osc(b: &[u8], _flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    let default_key =
        |b: &[u8]| Event::Key(KeyEvent::Down(Code::Char(b[1] as char)).with_meta(Meta::Alt));
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full OSC sequence.
            return (0, None);
        }
        // Shortcut if this is an alt+] key.
        return (2, Some(default_key(b)));
    }

    let mut i = 0;
    if b[i] == OSC || b[i] == ESC {
        i += 1;
    }
    if i < b.len() && b[i - 1] == ESC && b[i] == b']' {
        i += 1;
    }

    // Parse the OSC command number. An OSC sequence is terminated by a
    // BEL, ESC, or ST character.
    let mut cmd: i32 = -1;
    while i < b.len() && b[i].is_ascii_digit() {
        if cmd == -1 {
            cmd = 0;
        } else {
            cmd *= 10;
        }
        cmd += (b[i] - b'0') as i32;
        i += 1;
    }

    let mut start = 0;
    if i < b.len() && b[i] == b';' {
        // Mark the start of the sequence data.
        i += 1;
        start = i;
    }

    // Advance to the end of the sequence.
    while i < b.len() && !matches!(b[i], BEL | ESC | ST | CAN | SUB) {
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
                if cmd == -1 || (start == 0 && end == 2) {
                    return (2, Some(default_key(b)));
                }

                // No valid ST terminator: this is a cancelled sequence
                // and should be ignored.
                return (i, ignored(&b[..i]));
            }
            i += 1;
        }
        _ => {}
    }

    if end <= start {
        return (i, unknown(&b[..i]));
    }

    // Terminal color reports (OSC 10/11/12) and the clipboard reply
    // (OSC 52) live at `b[start..end]`; they have no Event variants (and
    // need xparse_color/base64 helpers).
    // @RESTORE(Event::{Foreground,Background,Cursor}Color, Event::Clipboard):
    #[cfg(any())]
    {
        let data = &b[start..end];
        match cmd {
            10 => return (i, Some(Event::ForegroundColor(xparse_color(data)))),
            11 => return (i, Some(Event::BackgroundColor(xparse_color(data)))),
            12 => return (i, Some(Event::CursorColor(xparse_color(data)))),
            52 => {
                let mut parts = data.splitn(2, |&c| c == b';');
                let (sel, payload) = (parts.next().unwrap_or_default(), parts.next());
                let (Some(&sel), Some(payload)) = (sel.first(), payload) else {
                    return (
                        i,
                        Some(Event::Clipboard {
                            selection: None,
                            content: String::new(),
                        }),
                    );
                };

                let content = match base64_decode(payload) {
                    Some(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                    None => String::from_utf8_lossy(payload).into_owned(),
                };
                return (
                    i,
                    Some(Event::Clipboard {
                        selection: Some(sel as char),
                        content,
                    }),
                );
            }
            _ => {}
        }
    }

    (i, unknown_osc(&b[..i]))
}
