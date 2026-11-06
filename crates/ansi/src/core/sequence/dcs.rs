use crate::core::Parameterized;
use crate::{AnsiChars, DataString, Inter, Intermediates, Prefix, St};
use crate::{Escape, control::*};
use crate::{Final, Param, Parameters, Params};
use crate::{SequenceKind, SequenceLike};
use maybe::Maybe;
use std::io::Write;
use utils::NestedInfallibleMut;

/// An owned Device Control Sequence (`ESC P`, terminated by `ST`).
///
/// Carries a data string in addition to the usual CSI parts — used e.g. for
/// Sixel graphics and DECRQSS. See [`SequenceLike`](crate::SequenceLike) for
/// the shared read API.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DcsSequence {
    /// The private prefix bytes (e.g. `>` or `?`), if any.
    pub prefix: Prefix,
    /// The `;`/`:`-separated parameter string.
    pub params: Parameters,
    /// The intermediate bytes, if any.
    pub intermediates: Intermediates,
    /// The payload between the parameters and the `ST` terminator.
    pub data: DataString,
    /// The string terminator (`ST`).
    pub final_char: St,
}

impl DcsSequence {
    /// An empty `DCS` with no prefix, parameters or data.
    pub fn new() -> Self {
        Self {
            prefix: Prefix::None,
            intermediates: Intermediates::empty(),
            params: Parameters::new(),
            data: DataString::empty(),
            final_char: St::None,
        }
    }

    /// Sets the private prefix, dropping it if `prefix` doesn't convert.
    pub fn with_prefix<T>(mut self, prefix: T) -> Self
    where
        Prefix: TryFrom<T>,
    {
        self.prefix = prefix.try_into().unwrap_or_default();
        self
    }

    /// Extends the intermediate bytes.
    pub fn with_intermediates<T>(mut self, intermediates: impl IntoIterator<Item = T>) -> Self
    where
        Intermediates: Extend<T>,
    {
        self.intermediates.extend(intermediates);
        self
    }

    /// Appends a new main parameter (a single value or subparameter group).
    pub fn with_param<T: Into<Param>>(mut self, params: impl IntoIterator<Item = T>) -> Self {
        self.params.push_group(params);
        self
    }

    /// Appends several main parameters, each a group of values.
    pub fn with_params<T: Into<Param>, Group: IntoIterator<Item = T>>(
        mut self,
        params: impl IntoIterator<Item = Group>,
    ) -> Self {
        for group in params {
            self.params.push_group(group);
        }
        self
    }

    /// Extends the payload data.
    pub fn with_data(mut self, data: &[u8]) -> Self {
        self.data.extend_from_slice(data);
        self
    }

    /// Sets the string terminator, keeping the old one if `final_char`
    /// doesn't convert.
    pub fn with_final_char<T>(mut self, final_char: T) -> Self
    where
        St: TryFrom<T>,
    {
        if let Ok(final_char) = St::try_from(final_char) {
            self.final_char = final_char;
        }
        self
    }
}
impl SequenceLike for DcsSequence {
    type Borrowed<'a>
        = Dcs<'a>
    where
        Self: 'a;
    type Owned = Self;
    fn kind(&self) -> SequenceKind {
        SequenceKind::Dcs
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates.as_slice()
    }
    fn final_char(&self) -> Final {
        self.final_char.try_into().unwrap_or_default()
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params.as_params())
    }
    fn data(&self) -> Option<&[u8]> {
        Some(&self.data)
    }

    fn as_seq(&self) -> Dcs<'_> {
        Dcs {
            prefix: &self.prefix,
            final_char: &self.final_char,
            intermediates: &self.intermediates,
            params: self.params.as_params(),
            data: &self.data,
        }
    }

    fn to_sequence(&self) -> Self::Owned {
        self.clone()
    }
}

impl Escape for DcsSequence {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}

/// A borrowed view of a [`DcsSequence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dcs<'a> {
    /// The private prefix bytes, if any.
    pub prefix: &'a Prefix,
    /// The parameter string.
    pub params: Params<'a>,
    /// The intermediate bytes, if any.
    pub intermediates: &'a [Inter],
    /// The payload data.
    pub data: &'a [u8],
    /// The string terminator.
    pub final_char: &'a St,
}
impl Default for Dcs<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Dcs<'_> {
    /// An empty `DCS` view (no prefix, parameters or data).
    pub fn new() -> Self {
        Self {
            prefix: &Prefix::None,
            intermediates: &[],
            params: Params::new(),
            data: &[],
            final_char: &St::None,
        }
    }
}
impl SequenceLike for Dcs<'_> {
    type Borrowed<'a>
        = Dcs<'a>
    where
        Self: 'a;
    type Owned = DcsSequence;
    fn kind(&self) -> SequenceKind {
        SequenceKind::Dcs
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates
    }
    fn final_char(&self) -> Final {
        (*self.final_char).try_into().unwrap_or_default()
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params)
    }
    fn data(&self) -> Option<&[u8]> {
        Some(self.data)
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        self.clone()
    }

    fn to_sequence(&self) -> Self::Owned {
        DcsSequence {
            prefix: *self.prefix,
            final_char: *self.final_char,
            intermediates: Intermediates::from(self.intermediates),
            params: self.params.to_parameters(),
            data: DataString::new(self.data),
        }
    }
}
impl Escape for Dcs<'_> {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        w.write_all(&[ESC, DCS])?;
        w.write_escape(self.params)?;
        if !self.intermediates.is_empty() {
            w.write_all(self.intermediates.as_bytes())?;
        }

        w.write_all(self.data)?;

        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dcs_escapes_with_dcs_intro() {
        // Regression: `Dcs::escape` used to open with `[ESC, OSC]`, emitting
        // DCS payloads as OSC sequences.
        let mut out = Vec::new();
        DcsSequence::new()
            .with_param([63])
            .with_data(b"*|q")
            .escape(&mut out)
            .unwrap();
        assert_eq!(out, [ESC, DCS, b'6', b'3', b'*', b'|', b'q']);
    }
}
