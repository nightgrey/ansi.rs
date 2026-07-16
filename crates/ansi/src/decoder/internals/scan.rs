use utils::Incremental;
use crate::Control::ESC;
use crate::{Final, Inter, ParametersAccumulator, Prefix, Separator};

/// The small, cheap-to-return metadata of a scanned CSI/DCS prologue. The
/// (large) parameters are written into a caller-owned accumulator instead of
/// being returned by value — returning the full [`ParametersArray`] here
/// forced two ~132-byte memcpies per sequence (the `into_inner` move plus the
/// caller's destructure), which profiling showed dominated the CSI hot path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scan {
    pub prefix: Prefix,
    pub intermediate: Inter,
    pub final_byte: Final,
}
/// Scans the `intro [private-marker] params intermediates final-byte`
/// prologue shared by CSI and DCS sequences, accumulating parameters into
/// `params` (which the caller reads back via [`ParametersAccumulator::as_params`]).
pub fn scan(
    bytes: &[u8],
    intro_8bit: u8,
    intro_7bit: u8,
    more: bool,
    params: &mut ParametersAccumulator,
) -> Incremental<Scan> {
    let mut i = 0;
    if bytes[i] == intro_8bit || bytes[i] == ESC {
        i += 1;
    }
    if i < bytes.len() && bytes[i - 1] == ESC && bytes[i] == intro_7bit {
        i += 1;
    }

    let mut prefix = Prefix::None;
    let mut intermediate = Inter::None;
    let mut final_byte = Final::None;

    // Parameter bytes span 0x30..=0x3F (digits, `:`, `;`, and the private
    // markers `<=>?`). Scan them directly, breaking on the first byte outside
    // the range — for the short parameter strings the decoder sees this beats
    // a separate SIMD skip pass plus a byte-by-byte re-scan.
    while params.len() < params.capacity() && i < bytes.len() {
        let byte = bytes[i];
        match byte {
            b'0'..=b'9' => params.digit(byte),
            b':' => params.separate(Separator::Sub),
            b';' => params.separate(Separator::Main),
            // 0x3C..=0x3F: private-parameter markers `<`, `=`, `>`, `?`.
            0x3C..=0x3F => prefix = unsafe { Prefix::from_u8_unchecked(byte) },
            _ => break,
        }
        i += 1;
    }

    params.finish();

    // Intermediate bytes span 0x20..=0x2F; the decoder only keeps the last.
    while i < bytes.len() && (0x20..=0x2F).contains(&bytes[i]) {
        intermediate = unsafe { Inter::from_u8_unchecked(bytes[i]) };
        i += 1;
    }

    if (i >= bytes.len()) || (!Final::matches(bytes[i])) {
        if more {
            return Incremental::Advance(i);
        }

        return Incremental::Ok(Scan { prefix, intermediate, final_byte }, i);
    }

    final_byte = unsafe { Final::from_u8_unchecked(bytes[i]) };
    i += 1;

    Incremental::Ok(Scan { prefix, intermediate, final_byte }, i)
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
        let a = Parameters::<2>::from_iter([1, 5]);
    }
}