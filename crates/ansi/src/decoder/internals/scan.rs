use crate::Control::ESC;
use crate::parser::{skip::*, Action, InlineParser, State};
use crate::{ParametersAccumulator, ParametersArray, Prefix, Separator};

/// Outcome of [`scan`]: the shared `intro, [private-marker prefix],
/// params, intermediates, final byte` shape of a CSI/DCS sequence (DCS then
/// continues into a string payload up to ST — that part is caller-specific).
#[derive(Debug, PartialEq)]
pub enum Start {
    /// `more` was true and the final byte hasn't arrived yet.
    Incomplete,
    /// `len` bytes were scanned with no final byte found — either the
    /// sequence was malformed (routed through the state machine's `Ignore`
    /// states) or the buffer ran out; only returned when `more` is false.
    /// `intermediate` is the last intermediate byte seen, if any (`0`
    /// otherwise), kept for URxvt's `CSI <number> $` quirk.
    NoFinal { len: usize, intermediate: u8 },
    Done {
        len: usize,
        prefix: u8,
        params: ParametersArray,
        intermediate: u8,
        final_byte: u8,
    },
}

/// Scans the `intro [private-marker] params intermediates final-byte`
/// prologue shared by CSI and DCS sequences, driving the crate's shared VT
/// state machine ([`InlineParser`]/`state.rs`) instead of hand-rolled byte
/// ranges — the same grammar `CSI`/`DCS` dispatch is built from, so a
/// private marker is only accepted in the leading position, and a
/// malformed sequence (e.g. two markers) is routed through the state
/// machine's own `*Ignore` states rather than silently accepted.
///
/// Parameters are collected by a [`ParametersAccumulator`] as
/// `Action::Param` transitions arrive, keeping an omitted parameter as
/// [`Param::None`](crate::Param::None) instead of collapsing it to `0`: the
/// decoder needs to tell `CSI ; 5 ~` (first parameter omitted) apart from
/// `CSI 0 ; 5 ~` (explicit `0`) for a handful of position-dependent
/// defaults (an omitted kitty modifier means `1`, an omitted mode-report
/// value `-1`, …).
///
/// `intro_8bit`/`intro_7bit` are the sequence's 8-bit control byte and the
/// ASCII byte following `ESC` in its 7-bit form (`CSI`/`'['` or
/// `DCS`/`'P'`). `entry_state` is where the state machine should start
/// scanning right after the introducer (`State::CsiEntry`/`DcsEntry`).
///
/// A CSI final byte dispatches via `Action::CsiDispatch`, landing back in
/// `State::Ground`; a DCS final byte instead *enters* `State::DcsData` (its
/// payload phase). Both are treated as "the prologue is done" — the loop
/// stops on reaching either state, recording a final byte only for a
/// genuine dispatch (`Action::CsiDispatch`, or entering `DcsData`) so a
/// malformed sequence correctly reports [`Start::NoFinal`].
pub fn scan_parser(
    bytes: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    entry_state: State,
    more: bool,
) -> Start {
    let mut i = 0;
    if bytes[i] == intro_8bit || bytes[i] == ESC {
        i += 1;
    }
    if i < bytes.len() && bytes[i - 1] == ESC && bytes[i] == intro_7bit {
        i += 1;
    }

    let mut params = ParametersAccumulator::default();
    let mut prefix = 0u8;
    let mut intermediate = 0u8;
    let mut final_byte = 0u8;

    let mut parser = InlineParser::new(&bytes[i..]).with(entry_state);
    while let Some(t) = parser.next() {
        match t.action {
            Action::Param => match t.byte() {
                digit @ b'0'..=b'9' => params.digit(digit),
                b':' => params.separate(Separator::Sub),
                b';' => params.separate(Separator::Main),
                // Private markers (`< = > ?`): only meaningful in the
                // leading position; a repeat is consumed but ignored.
                marker if prefix == 0 => prefix = marker,
                _ => {}
            },
            Action::Collect => intermediate = t.byte(),
            Action::CsiDispatch => final_byte = t.byte(),
            _ => {}
        }
        if t.state == State::Ground || t.state == State::DcsData {
            if t.state == State::DcsData {
                final_byte = t.byte();
            }
            break;
        }
    }
    params.finish();
    i += parser.len;

    if final_byte == 0 {
        if more && i >= bytes.len() {
            return Start::Incomplete;
        }
        return Start::NoFinal { len: i, intermediate };
    }

    Start::Done {
        len: i,
        prefix,
        params: params.into_inner(),
        intermediate,
        final_byte,
    }
}

pub fn scan(
    bytes: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    entry_state: State,
    more: bool,
) -> Start {
    let mut i = 0;
    if bytes[i] == intro_8bit || bytes[i] == ESC {
        i += 1;
    }
    if i < bytes.len() && bytes[i - 1] == ESC && bytes[i] == intro_7bit {
        i += 1;
    }


    let mut params = ParametersAccumulator::default();
    let mut prefix = 0u8;
    let mut intermediate = 0u8;
    let mut final_byte = 0u8;
    // Initial (private marker) byte in the range 0x3C..=0x3F. The param
    // scan below consumes it, since it falls in the 0x30..=0x3F range.
    // Scan parameter bytes in the range 0x30..=0x3F.

    let params_end = i + skip_params(&bytes[i..]);
    while params.len() < params.capacity() && i < params_end {
        let byte = bytes[i];
        match byte {
            b'0'..=b'9' => params.digit(byte),
            b':' => params.separate(Separator::Sub),
            b';' => params.separate(Separator::Main),
            _ if Prefix::matches(byte) => prefix = byte,
            _ => {}
        }
        i += 1;
    }

  params.finish();

    let intermediate_end = i + skip_intermediates(&bytes[i..]);
    // Scan intermediate bytes in the range 0x20..=0x2F.
    while i < intermediate_end {
        intermediate = bytes[i];
        i += 1;
    }

    // Scan the final byte in the range 0x40..=0x7E.
    if i >= bytes.len() || !(0x40..=0x7E).contains(&bytes[i]) {
        if more && i >= bytes.len() {
            return Start::Incomplete;
        }
        if intermediate == b'$' && i > 0 && bytes[i - 1] == b'$' {
            dbg!("bla");

            // let mut buf: SmallVec<u8, 32> = SmallVec::from(&b[..i - 1]);
            // buf.push(b'~');
            // // The reconstructed buffer is complete by construction.
            // let (n, ev) = parse_csi(&buf, flags, false);
            // if let Some(Event::Key(mut k)) = ev {
            //     k.meta |= Meta::Shift;
            //     return (n, Some(Event::Key(k)));
            // }
        }
        return Start::NoFinal { len: i, intermediate };
    }

    final_byte = bytes[i];

    i += 1;

    Start::Done {
        len: i,
        prefix,
        params: params.into_inner(),
        intermediate,
        final_byte
    }
}
#[cfg(test)]
mod tests {
    use crate::{DecoderFlags, Event, Key, KeyEvent, Meta, MetaEvent, Param};
    use crate::Control::CSI;
    use super::*;


    fn parse_csi_emulation(bytes: &[u8]) -> Option<Start> {
        if bytes.len() == 2 && bytes[0] == ESC {
            return None;
        }

        Some(scan(bytes, CSI, b'[', State::CsiEntry, false))
    }

    #[test]
    fn consumed_without_event() {
        // Sequences we recognize but have no Event variant for are consumed
        // whole, not decoded as keys.
        assert_eq!(parse_csi_emulation(b"\x1b[200~"), Some(Start::Done { len: 6, prefix: 0, params: ParametersArray::from_iter([Param::Some(200)]), intermediate: 0, final_byte: 126 }));
        // assert_eq!(parse_csi_emulation(b"\x1b[?1;2c"), Some(Start::NoFinal { len: 5, intermediate: 0 }));
        // assert_eq!(parse_csi_emulation(b"\x1b[10;20R"), Some(Start::NoFinal { len: 6, intermediate: 0 }));
        // assert_eq!(parse_csi_emulation(b"\x1b]11;rgb:1e1e/2e2e/3e3e\x1b\\"), Some(Start::NoFinal { len: 27, intermediate: 0 }));
        // assert_eq!(parse_csi_emulation(b"\x1bP>|kitty(0.32.2)\x1b\\"), Some(Start::NoFinal { len: 23, intermediate: 0 }));
    }
}