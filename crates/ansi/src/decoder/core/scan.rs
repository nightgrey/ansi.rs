use utils::Incremental;
use crate::Control::ESC;
use crate::parser::{skip::*};
use crate::{CsiSequence, Final, Inter, Intermediates, ParametersAccumulator, ParametersArray, Prefix};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSequence {
    pub prefix: Prefix,
    pub params: ParametersArray,
    pub intermediate: Inter,
    pub final_char: Final,
}
/// Scans the `intro [private-marker] params intermediates final-byte`
/// prologue shared by CSI and DCS sequences
pub fn sequence(
    bytes: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    more: bool,
) -> Incremental<DecodedSequence> {
    let mut i = 0;
    if bytes[i] == intro_8bit || bytes[i] == ESC {
        i += 1;
    }
    if i < bytes.len() && bytes[i - 1] == ESC && bytes[i] == intro_7bit {
        i += 1;
    }


    let mut params = ParametersAccumulator::default();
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
            _ if Prefix::matches(byte) => prefix = unsafe { Prefix::from_u8_unchecked(byte) },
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

        return Incremental::Ok(DecodedSequence {
            prefix,
            params: params.into_inner(),
            intermediate,
            final_char
        }, i);
    }

    final_char = unsafe { Final::from_u8_unchecked(bytes[i]) };

    i += 1;

    Incremental::Ok(DecodedSequence {
        prefix,
        params: params.into_inner(),
        intermediate,
        final_char
    }, i )
}