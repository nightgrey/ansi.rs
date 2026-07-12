use derive_more::{Deref, DerefMut, From, Index, IndexMut, Into, IntoIterator};
use std::ops::Deref;
use tinyvec::ArrayVec;

/// A CSI/DCS numeric parameter of the *input decoder*. `none` marks a
/// parameter that was omitted, `subs` one that is followed by a `:`
/// subparameter (mirrors the reference decoder's `HasMoreFlag`).
///
/// This is deliberately not the crate-level [`crate::Param`]: input
/// decoding must distinguish an omitted parameter from an explicit 0,
/// because the reference decoder defaults omitted parameters per position
/// (an omitted kitty modifier means 1, an omitted mode report value -1, …),
/// while the canonical model defines omitted as 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    pub value: u16,
    pub none: bool,
    pub subs: bool,
}

impl Param {
    pub const NONE: Self = Self {
        value: 0,
        none: true,
        subs: false,
    };

    pub fn new(value: u16) -> Self {
        Self {
            value,
            none: false,
            subs: false,
        }
    }

    /// The parameter's value, or `default` if the parameter was omitted.
    pub fn get_or(self, default: u16) -> u16 {
        if self.none { default } else { self.value }
    }
}

impl Default for Param {
    fn default() -> Self {
        Self::NONE
    }
}

/// Inline (stack-allocated) storage for the parameters of one CSI/DCS
/// sequence, capped at 32 entries — the ECMA-48 maximum.
#[derive(
    Debug, Clone, Copy, Default, Deref, DerefMut, Index, IndexMut, IntoIterator, From, Into,
)]
#[repr(transparent)]
pub struct Parameters(ArrayVec<[Param; 32]>);
impl Parameters {
    pub fn new() -> Self {
        Self(ArrayVec::new())
    }

    /// Scans the parameter bytes (`0x30..=0x3F`) at the start of `b` into a
    /// flat parameter list.
    ///
    /// Digits accumulate into the current parameter (saturating at
    /// `u16::MAX`); `;` and `:` finish a parameter, `:` additionally marking
    /// it as followed by a subparameter (`subs`). An omitted parameter is
    /// recorded as [`Param::NONE`], so positions are preserved and omission
    /// stays distinguishable from an explicit 0. Private-marker bytes
    /// (`<` `=` `>` `?`) carry no value but are consumed — callers peek the
    /// marker before scanning.
    ///
    /// Returns the number of bytes consumed and the parameters. The trailing
    /// parameter is only recorded if at least one byte was consumed (`CSI u`
    /// has no parameters, `CSI ? u` has one omitted one), and scanning stops
    /// early once the list is full, mirroring the reference decoder.
    pub fn from_scan(bytes: &[u8]) -> (usize, Self) {
        let mut params = Parameters::new();
        let mut param = Param::NONE;

        let mut i = 0;
        while i < bytes.len()
            && params.len() < params.capacity()
            && (0x30..=0x3F).contains(&bytes[i])
        {
            match bytes[i] {
                b'0'..=b'9' => {
                    param.none = false;
                    param.value = param
                        .value
                        .saturating_mul(10)
                        .saturating_add(u16::from(bytes[i] - b'0'));
                }
                b':' | b';' => {
                    param.subs = bytes[i] == b':';
                    params.push(param);
                    param = Param::NONE;
                }
                // Private markers: consumed, no value.
                _ => {}
            }
            i += 1;
        }

        if i > 0 {
            // The final parameter has no trailing separator.
            let _ = params.try_push(param);
        }

        (i, params)
    }

    /// The parameter at `i`, or `None` when out of range.
    pub fn get(self, i: usize) -> Option<Param> {
        self.0.get(i).copied()
    }

    /// The value at `i`; `default` when the parameter was omitted *or* is
    /// out of range.
    pub fn get_or(self, i: usize, default: u16) -> u16 {
        self.get(i).map_or(default, |p| p.get_or(default))
    }

    pub fn get_or_int(self, i: i16, default: i16) -> i16 {
        self.get(i as usize)
            .map_or(default, |p| p.get_or(default as u16) as i16)
    }

    /// The explicitly given value at `i`: `None` when the parameter was
    /// omitted or is out of range.
    pub fn get_value(self, i: usize) -> Option<u16> {
        self.get(i).filter(|p| !p.none).map(|p| p.value)
    }

    pub fn get_value_int(self, i: i16) -> Option<i16> {
        self.get(i as usize)
            .filter(|p| !p.none)
            .map(|p| p.value as i16)
    }

    /// Iterates over `;`-separated parameter groups: each group is a main
    /// parameter followed by its `:` subparameters.
    pub fn groups(&self) -> impl Iterator<Item = Params<'_>> {
        self.0.split_inclusive(|p| !p.subs).map(Params)
    }

    pub fn as_params(&self) -> Params<'_> {
        Params(self.0.as_slice())
    }
}

/// A borrowed view of accumulated parameters. Derefs to `[Param]` for
/// `len`/`is_empty`/`iter`/indexing.
#[derive(
    Debug, Clone, Copy, Default, Deref, DerefMut, Index, IndexMut, IntoIterator, From, Into,
)]
pub struct Params<'a>(&'a [Param]);

impl<'a> Params<'a> {
    pub fn new(params: &'a [Param]) -> Self {
        Self(params)
    }

    /// The parameter at `i`, or `None` when out of range.
    pub fn get(self, i: usize) -> Option<Param> {
        self.0.get(i).copied()
    }

    /// The value at `i`; `default` when the parameter was omitted *or* is
    /// out of range.
    pub fn get_or(self, i: usize, default: u16) -> u16 {
        self.get(i).map_or(default, |p| p.get_or(default))
    }

    pub fn get_or_int(self, i: i16, default: i16) -> i16 {
        self.get(i as usize)
            .map_or(default, |p| p.get_or(default as u16) as i16)
    }

    /// The explicitly given value at `i`: `None` when the parameter was
    /// omitted or is out of range.
    pub fn get_value(self, i: usize) -> Option<u16> {
        self.get(i).filter(|p| !p.none).map(|p| p.value)
    }

    pub fn get_value_int(self, i: i16) -> Option<i16> {
        self.get(i as usize)
            .filter(|p| !p.none)
            .map(|p| p.value as i16)
    }

    /// Iterates over `;`-separated parameter groups: each group is a main
    /// parameter followed by its `:` subparameters.
    pub fn groups(self) -> impl Iterator<Item = Params<'a>> {
        self.0.split_inclusive(|p| !p.subs).map(Params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(b: &[u8]) -> (usize, Vec<Param>) {
        let (n, params) = Parameters::from_scan(b);
        (n, params.to_vec())
    }

    /// A plain parameter.
    fn p(value: u16) -> Param {
        Param {
            value,
            none: false,
            subs: false,
        }
    }

    /// A parameter followed by a `:` subparameter.
    fn ps(value: u16) -> Param {
        Param {
            subs: true,
            ..p(value)
        }
    }

    #[test]
    fn scan_stops_at_the_final_byte() {
        assert_eq!(scan(b"1;5A"), (3, vec![p(1), p(5)]));
        assert_eq!(scan(b"u"), (0, vec![]));
    }

    #[test]
    fn subparameters() {
        // Kitty: codepoint:alternates ; modifiers:event-type.
        assert_eq!(scan(b"97:65;2:3u"), (9, vec![ps(97), p(65), ps(2), p(3)]));
    }

    #[test]
    fn omitted_parameters_keep_their_position() {
        assert_eq!(scan(b";5H"), (2, vec![Param::NONE, p(5)]));
        assert_eq!(scan(b"1;~"), (2, vec![p(1), Param::NONE]));

        // ...and stay distinguishable from an explicit 0.
        let (_, params) = Parameters::from_scan(b";0~");
        let pa = Params::new(&params);
        assert_eq!(pa.get_or(0, 7), 7);
        assert_eq!(pa.get_value(0), None);
        assert_eq!(pa.get_or(1, 7), 0);
        assert_eq!(pa.get_value(1), Some(0));
    }

    #[test]
    fn private_markers_carry_no_value() {
        // The marker is consumed (the caller peeked it beforehand)...
        assert_eq!(scan(b"?997;1n"), (6, vec![p(997), p(1)]));
        // ...but a bare marker still yields one omitted parameter.
        assert_eq!(scan(b"?u"), (1, vec![Param::NONE]));
    }

    #[test]
    fn values_saturate() {
        assert_eq!(scan(b"99999~"), (5, vec![p(u16::MAX)]));
    }

    #[test]
    fn groups() {
        let (_, params) = Parameters::from_scan(b"97:65;2:3u");
        let groups: Vec<_> = Params::new(&params).groups().map(|g| g.to_vec()).collect();
        assert_eq!(groups, vec![vec![ps(97), p(65)], vec![ps(2), p(3)]]);
    }
}
