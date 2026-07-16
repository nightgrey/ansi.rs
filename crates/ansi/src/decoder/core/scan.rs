use crate::Control::ESC;
use crate::parser::skip::*;
use crate::{
    CsiSequence, Final, Inter, Intermediates, ParametersAccumulator, ParametersArray, Prefix,
};
use utils::Incremental;

/// The small, cheap-to-return metadata of a scanned CSI/DCS prologue. The
/// (large) parameters are written into a caller-owned accumulator instead of
/// being returned by value — returning the full [`ParametersArray`] here
/// forced two ~132-byte memcpies per sequence (the `into_inner` move plus the
/// caller's destructure), which profiling showed dominated the CSI hot path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSequence {
    pub prefix: Prefix,
    pub intermediate: Inter,
    pub final_char: Final,
}

/// Scans the `intro [private-marker] params intermediates final-byte`
/// prologue shared by CSI and DCS sequences, accumulating parameters into
/// `params` (which the caller reads back via [`ParametersAccumulator::as_params`]).
pub fn sequence(
    bytes: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    more: bool,
    params: &mut ParametersAccumulator,
) -> Incremental<DecodedSequence> {
    let mut i = 0;
    if bytes[i] == intro_8bit || bytes[i] == ESC {
        i += 1;
    }
    if i < bytes.len() && bytes[i - 1] == ESC && bytes[i] == intro_7bit {
        i += 1;
    }

    let mut prefix = Prefix::None;
    let mut intermediate = Inter::None;
    let mut final_char = Final::None;

    let params_end = i + skip_params(&bytes[i..]);

    while params.len() < params.capacity() && i < params_end {
        let byte = bytes[i];
        match byte {
            b'0'..=b'9' => params.digit(byte),
            b':' => params.split_sub(),
            b';' => params.split(),
            // 0x3C..=0x3F: private-parameter markers `<`, `=`, `>`, `?`.
            0x3C..=0x3F => prefix = unsafe { Prefix::from_u8_unchecked(byte) },
            _ => {}
        }
        i += 1;
    }

    params.flush();

    let intermediate_end = i + skip_intermediates(&bytes[i..]);

    // Scan intermediate bytes in the range 0x20..=0x2F.
    while i < intermediate_end {
        debug_assert!(intermediate == Inter::None);
        intermediate = unsafe { Inter::from_u8_unchecked(bytes[i]) };
        i += 1;
    }

    if (i >= bytes.len()) || (!Final::matches(bytes[i])) {
        if more {
            return Incremental::Advance(i);
        }

        return Incremental::Ok(
            DecodedSequence {
                prefix,
                intermediate,
                final_char,
            },
            i,
        );
    }

    final_char = unsafe { Final::from_u8_unchecked(bytes[i]) };

    i += 1;

    Incremental::Ok(
        DecodedSequence {
            prefix,
            intermediate,
            final_char,
        },
        i,
    )
}
