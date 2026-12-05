use crate::core::Parameterized;
use crate::{
    AnsiChars, Escape, Final, Inter, Intermediates, Param, Parameters, Params, Prefix, control::*,
};
use crate::{SequenceKind, SequenceLike};
use maybe::Maybe;
use std::io::Write;

/// An owned Command Sequence Introducer (`ESC [`).
///
/// The most common family — cursor movement, SGR, erase, modes. See
/// [`SequenceLike`] for the shared read API.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CsiSequence {
    /// The private prefix bytes (e.g. `>` or `?`), if any.
    pub prefix: Prefix,
    /// The `;`/`:`-separated parameter string.
    pub params: Parameters,
    /// The intermediate bytes, if any.
    pub intermediates: Intermediates,
    /// The final byte that closes the sequence (e.g. `m`, `H`).
    pub final_char: Final,
}

impl CsiSequence {
    /// An empty `CSI` with no prefix, parameters or intermediates.
    pub fn new() -> Self {
        Self {
            prefix: Prefix::None,
            intermediates: Intermediates::empty(),
            params: Parameters::new(),
            final_char: Final::None,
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

    /// Sets the final byte, keeping the old one if `final_char` doesn't
    /// convert.
    pub fn with_final_char<T>(mut self, final_char: T) -> Self
    where
        Final: TryFrom<T>,
    {
        if let Ok(final_char) = Final::try_from(final_char) {
            self.final_char = final_char;
        }
        self
    }
}

impl SequenceLike for CsiSequence {
    type Borrowed<'a> = Csi<'a>;
    type Owned = Self;

    fn kind(&self) -> SequenceKind {
        SequenceKind::Csi
    }
    fn intermediates(&self) -> &[Inter] {
        &self.intermediates
    }
    fn final_char(&self) -> Final {
        self.final_char
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(Params::from(&self.params))
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        Csi {
            prefix: &self.prefix,
            final_char: &self.final_char,
            intermediates: &self.intermediates,
            params: self.params.as_params(),
        }
    }

    fn to_sequence(&self) -> Self::Owned {
        self.clone()
    }
}

impl Escape for CsiSequence {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}

/// A borrowed view of a [`CsiSequence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csi<'a> {
    /// The private prefix bytes, if any.
    pub prefix: &'a Prefix,
    /// The intermediate bytes, if any.
    pub intermediates: &'a [Inter],
    /// The parameter string.
    pub params: Params<'a>,
    /// The final byte that closes the sequence.
    pub final_char: &'a Final,
}
impl Default for Csi<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Csi<'_> {
    /// An empty `CSI` view (no prefix, parameters or intermediates).
    pub fn new() -> Self {
        Self {
            prefix: &Prefix::None,
            intermediates: &[],
            params: Params::new(),
            final_char: &Final::None,
        }
    }
}
impl<'a> SequenceLike for Csi<'a> {
    type Borrowed<'b>
        = Csi<'b>
    where
        Self: 'b;
    type Owned = CsiSequence;
    fn kind(&self) -> SequenceKind {
        SequenceKind::Csi
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates
    }
    fn final_char(&self) -> Final {
        *self.final_char
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params)
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        self.clone()
    }

    fn to_sequence(&self) -> Self::Owned {
        CsiSequence {
            prefix: *self.prefix,
            final_char: *self.final_char,
            intermediates: Intermediates::from(self.intermediates),
            params: self.params.to_parameters(),
        }
    }
}

impl Escape for Csi<'_> {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        w.write_all(&[ESC, CSI])?;

        if self.prefix.is_some() {
            w.write_all(self.prefix.as_str().as_bytes())?;
        }

        w.write_escape(self.params)?;

        w.write_all(self.intermediates.as_bytes())?;

        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }
        Ok(())
    }
}
