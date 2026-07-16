use tinyvec::ArrayVec;
use utils::Incremental;
use crate::Control::ESC;
use crate::parser::{skip::*, Action, InlineParser, State};
use crate::{Final, Inter, ParametersAccumulator, ParametersArray, Prefix, Separator};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    pub prefix: Prefix,
    pub params: ParametersArray,
    pub intermediate: Inter,
    pub final_byte: Final,
}
/// Scans the `intro [private-marker] params intermediates final-byte`
/// prologue shared by CSI and DCS sequences
pub fn scan(
    bytes: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    more: bool,
) -> Incremental<Scan> {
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
    let mut final_byte = Final::None;

    let params_end = i + skip_params(&bytes[i..]);

    while params.len() < params.capacity() && i < params_end {
        let byte = bytes[i];
        match byte {
            b'0'..=b'9' => params.digit(byte),
            b':' => params.separate(Separator::Sub),
            b';' => params.separate(Separator::Main),
            _ if Prefix::matches(byte) => prefix = unsafe { Prefix::from_u8_unchecked(byte) },
            _ => {}
        }
        i += 1;
    }

  params.finish();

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

        return Incremental::Ok(Scan {
            prefix,
            params: params.into_inner(),
            intermediate,
            final_byte,
        }, i);
    }

        final_byte = unsafe { Final::from_u8_unchecked(bytes[i]) };

        i += 1;

    Incremental::Ok(Scan {
        prefix,
        params: params.into_inner(),
        intermediate,
        final_byte,
    } , i )
}
#[cfg(test)]
mod tests {
    use smallvec::SmallVec;
    use crate::{DecoderFlags, Param, Parameters};
    use crate::Control::CSI;
    use crate::decoder::internals::{parse_csi, parse_legacy_key};
    use crate::parameterized::NestedParameters;
    use super::*;

    #[test]
    fn consumed_without_event() {
        dbg!(scan(b"\x1b[1;5C", CSI, b'[', false));
        let a = Parameters::<2>::from_iter([1, 5]);
        dbg!(parse_legacy_key(b'C'.into(), a.as_params()));
    }
}