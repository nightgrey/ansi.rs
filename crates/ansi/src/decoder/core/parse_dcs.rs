use crate::Control::{DCS, ESC};
use crate::decoder::{DecoderOptions, parse_alt, sequence};
use crate::events::{Event, WithMeta, Key, KeyEvent, Meta};
use crate::skip::skip_osc_data;
use crate::{
    Accumulating, DataString, DcsSequence, Intermediates, Parameterized, Parameters,
    ParametersArray, Sequence, St,
};
use utils::Incremental;

pub fn parse_dcs(b: &[u8], _flags: DecoderOptions, more: bool) -> Incremental<Event> {
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full DCS sequence.
            return Incremental::Advance(0);
        }
        // Shortcut if this is an alt+P key.
        let c = (b[1] as char).to_ascii_lowercase();
        return Incremental::Ok(
            Event::Key(KeyEvent::Down(Key::Char(c)).and(Meta::Shift | Meta::Alt)),
            2,
        );
    }
    if let Some(is_alt) = parse_alt(b, more) {
        return if is_alt {
            Incremental::Ok(
                Event::Key(
                    KeyEvent::Down(Key::Char((b[1] as char).to_ascii_lowercase()))
                        .and(Meta::Alt | Meta::Shift),
                ),
                2,
            )
        } else {
            Incremental::Advance(0)
        };
    }
    let mut i = 0;
    if b[i] == DCS || b[i] == ESC {
        i += 1;
    }
    let mut accumulator = Accumulating::new(ParametersArray::<32>::new());

    let (sequence, mut i) = match sequence(b, more, &mut accumulator) {
        Incremental::Advance(len) => return Incremental::Advance(len),
        Incremental::Ok(sequence, len) => (sequence, len),
    };

    let params = accumulator.into_inner();

    let start = i; // start of the sequence data
    i += skip_osc_data(&b[start..]);

    if i >= b.len() {
        if more {
            // Truncated: the terminator may still arrive.
            return Incremental::Advance(0);
        }
        return Incremental::Ok(
            Event::Other(Sequence::Dcs(DcsSequence {
                params: Parameters::from_params(params.as_params()),
                prefix: sequence.prefix,
                intermediates: Intermediates::from([sequence.intermediate]),
                final_char: St::from_u8(sequence.final_char.to_u8()),
                data: DataString::new(&b[start..i]),
            })),
            i,
        );
    }

    let _end = i; // end of the sequence data
    i += 1;

    // Check the 7-bit ST (string terminator) character.
    if more && i >= b.len() && b[i - 1] == ESC {
        // Truncated: the `\` of a 7-bit ST may still arrive.
        return Incremental::Advance(0);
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
        match (prefix, intermediates, final_byte) {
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

    Incremental::Ok(
        Event::Other(Sequence::Dcs(DcsSequence {
            params: Parameters::from_params(params.as_params()),
            prefix: sequence.prefix,
            intermediates: Intermediates::from([sequence.intermediate]),
            final_char: St::from_u8(sequence.final_char.to_u8()),
            data: DataString::new(&b[start..i]),
        })),
        i,
    )
}
