use tinyvec::ArrayVec;

use crate::Param;

/// Inline (stack-allocated) storage for the parameters of one CSI/DCS
/// sequence, capped at 32 entries — the ECMA-48 maximum.
pub type ParamsNext = ArrayVec<[Param; 32]>;

/// Scans the parameter bytes (`0x30..=0x3F`) at the start of `b` into a
/// flat parameter list.
///
/// Digits accumulate into the current parameter (saturating at
/// `u16::MAX`); `;` finishes a main parameter, `:` finishes a parameter
/// whose successor is a subparameter ([`Param::Sub`]). Private-marker
/// bytes (`<` `=` `>` `?`) carry no value but are consumed — callers peek
/// the marker before scanning. An omitted parameter reads as 0
/// ([`Param::None`]).
///
/// Returns the number of bytes consumed and the parameters. The trailing
/// parameter is only recorded if at least one byte was consumed (`CSI u`
/// has no parameters, `CSI ? u` has one omitted one), and scanning stops
/// early once the list is full, mirroring the reference decoder.
pub fn scan_params(b: &[u8]) -> (usize, ParamsNext) {
    let mut params = ParamsNext::new();
    let mut value = 0u16;
    let mut sub = false;
    let param = |sub, value| {
        if sub {
            Param::Sub(value)
        } else {
            Param::Main(value)
        }
    };

    let mut i = 0;
    while i < b.len() && params.len() < params.capacity() && (0x30..=0x3F).contains(&b[i]) {
        match b[i] {
            b'0'..=b'9' => {
                value = value
                    .saturating_mul(10)
                    .saturating_add((b[i] - b'0') as u16);
            }
            b':' | b';' => {
                params.push(param(sub, value));
                value = 0;
                sub = b[i] == b':';
            }
            // Private markers: consumed, no value.
            _ => {}
        }
        i += 1;
    }

    if i > 0 {
        // The final parameter has no trailing separator.
        let _ = params.try_push(param(sub, value));
    }

    (i, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Param::{Main, Sub};

    fn scan(b: &[u8]) -> (usize, Vec<Param>) {
        let (n, params) = scan_params(b);
        (n, params.to_vec())
    }

    #[test]
    fn scan_stops_at_the_final_byte() {
        assert_eq!(scan(b"1;5A"), (3, vec![Main(1), Main(5)]));
        assert_eq!(scan(b"u"), (0, vec![]));
    }

    #[test]
    fn subparameters() {
        // Kitty: codepoint:alternates ; modifiers:event-type.
        assert_eq!(
            scan(b"97:65;2:3u"),
            (9, vec![Main(97), Sub(65), Main(2), Sub(3)])
        );
    }

    #[test]
    fn omitted_parameters_keep_their_position() {
        assert_eq!(scan(b";5H"), (2, vec![Main(0), Main(5)]));
        assert_eq!(scan(b"1;~"), (2, vec![Main(1), Main(0)]));
    }

    #[test]
    fn private_markers_carry_no_value() {
        // The marker is consumed (the caller peeked it beforehand)...
        assert_eq!(scan(b"?997;1n"), (6, vec![Main(997), Main(1)]));
        // ...but a bare marker still yields one omitted parameter.
        assert_eq!(scan(b"?u"), (1, vec![Main(0)]));
    }

    #[test]
    fn values_saturate() {
        assert_eq!(scan(b"99999~"), (5, vec![Main(u16::MAX)]));
    }
}
