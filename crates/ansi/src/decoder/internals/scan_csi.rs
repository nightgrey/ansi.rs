use crate::Control::ESC;
use crate::parser::{Action, InlineParser, State};
use crate::{ParametersAccumulator, ParametersArray, Separator};

/// Outcome of [`scan_prologue`]: the shared `intro, [private-marker prefix],
/// params, intermediates, final byte` shape of a CSI/DCS sequence (DCS then
/// continues into a string payload up to ST — that part is caller-specific).
pub enum Prologue {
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
/// malformed sequence correctly reports [`Prologue::NoFinal`].
pub fn scan_prologue(
    b: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    entry_state: State,
    more: bool,
) -> Prologue {
    let mut i = 0;
    if b[i] == intro_8bit || b[i] == ESC {
        i += 1;
    }
    if i < b.len() && b[i - 1] == ESC && b[i] == intro_7bit {
        i += 1;
    }

    let mut params = ParametersAccumulator::default();
    let mut prefix = 0u8;
    let mut intermediate = 0u8;
    let mut final_byte = 0u8;

    let mut parser = InlineParser::new(&b[i..]).with(entry_state);
    while let Some(t) = parser.next() {
        match t.action {
            Action::Param => match t.byte() {
                digit @ b'0'..=b'9' => params.add(digit),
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
        if more && i >= b.len() {
            return Prologue::Incomplete;
        }
        return Prologue::NoFinal { len: i, intermediate };
    }

    Prologue::Done {
        len: i,
        prefix,
        params: params.into_inner(),
        intermediate,
        final_byte,
    }
}
