use crate::Control::{ESC, DCS, ST};
use crate::decoder::{DecoderFlags, parse_maybe_alt, Prologue, scan_prologue, unknown, unknown_dcs};
use crate::events::{Event, MetaEvent, KeyEvent, Key, Meta};
use crate::parser::State;

pub fn parse_dcs(b: &[u8], _flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full DCS sequence.
            return (0, None);
        }
        // Shortcut if this is an alt+P key.
        let c = (b[1] as char).to_ascii_lowercase();
        return (
            2,
            Some(Event::Key(
                KeyEvent::Down(Key::Char(c)).and(Meta::Shift | Meta::Alt),
            )),
        );
    }
    if let Some(is_alt) = parse_maybe_alt(b, more) {
        return if is_alt {
            (
                2,
                Some(
                    KeyEvent::Down(Key::Char((b[1] as char).to_ascii_lowercase()))
                        .and(Meta::Alt | Meta::Shift)
                        .into(),
                ),
            )
        } else {
            (0, None)
        };
    }

    let (mut i, prefix, params, intermed, final_byte) = match scan_prologue(b, DCS, b'P', State::DcsEntry, more) {
        Prologue::Incomplete => return (0, None),
        Prologue::NoFinal { len, .. } => return (len, unknown(&b[..len])),
        Prologue::Done { len, prefix, params, intermediate, final_byte } => {
            (len, prefix, params, intermediate, final_byte)
        }
    };

    let start = i; // start of the sequence data
    while i < b.len() && b[i] != ST && b[i] != ESC {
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
    if more && i >= b.len() && b[i - 1] == ESC {
        // Truncated: the `\` of a 7-bit ST may still arrive.
        return (0, None);
    }
    if i < b.len() && b[i - 1] == ESC && b[i] == b'\\' {
        i += 1;
    }

    // None of the DCS responses map to a currently defined Event; the
    // sequence is consumed and dropped. The params are in `params`, the
    // payload at `b[start..end]`.
    // @RESTORE(Event::{Capability,TerminalVersion,TertiaryDeviceAttributes}):
    #[cfg(any())]
    {
        let pa = params.as_params();
        let data = &b[start..end];
        match (prefix, intermed, final_byte) {
            (0, b'+', b'r') => {
                // XTGETTCAP response. Param 1 means a valid response, 0 an
                // invalid one. Some terminals (e.g. kitty) report invalid
                // responses with their queries, i.e. querying "Tc" with
                // "\x1bP+q5463\x1b\\" returns "\x1bP0+r5463\x1b\\"; the specs
                // say invalid responses look like DCS 0 + r ST. Ignore
                // invalid responses and only report valid ones.
                //
                // See <https://invisible-island.net/xterm/ctlseqs/ctlseqs.html#h3-Operating-System-Commands>
                if pa.main_or(0, 0) == 1 {
                    return (i, Some(parse_termcap(data)));
                }
            }
            (b'>', 0, b'|') => {
                // XTVersion response
                return (
                    i,
                    Some(Event::TerminalVersion(
                        String::from_utf8_lossy(data).into_owned(),
                    )),
                );
            }
            (0, b'!', b'|') => {
                // Tertiary Device Attributes
                return (i, Some(parse_tertiary_dev_attrs(data)));
            }
            _ => {}
        }
    }
    let _ = (prefix, intermed, final_byte, params, start, end);

    (i, unknown_dcs(&b[..i]))
}
