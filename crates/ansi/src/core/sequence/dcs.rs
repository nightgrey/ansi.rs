use crate::core::Parameterized;
use crate::{AnsiChars, DataString, Inter, Intermediates, Prefix, St};
use crate::{Escape, control::*};
use crate::{Final, Param, Parameters, Params};
use crate::{SequenceKind, SequenceLike};
use maybe::Maybe;
use std::io::Write;
use utils::NestedInfallibleMut;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DcsSequence {
    pub prefix: Prefix,
    pub params: Parameters,
    pub intermediates: Intermediates,
    pub data: DataString,
    pub final_char: St,
}

impl DcsSequence {
    pub fn new() -> Self {
        Self {
            prefix: Prefix::None,
            intermediates: Intermediates::empty(),
            params: Parameters::new(),
            data: DataString::empty(),
            final_char: St::None,
        }
    }

    pub fn with_prefix<T>(mut self, prefix: T) -> Self
    where
        Prefix: TryFrom<T>,
    {
        self.prefix = prefix.try_into().unwrap_or_default();
        self
    }

    pub fn with_intermediates<T>(mut self, intermediates: impl IntoIterator<Item = T>) -> Self
    where
        Intermediates: Extend<T>,
    {
        self.intermediates.extend(intermediates);
        self
    }

    pub fn with_param<T: Into<Param>>(mut self, params: impl IntoIterator<Item = T>) -> Self {
        self.params.push_group(params);
        self
    }

    pub fn with_params<T: Into<Param>, Group: IntoIterator<Item = T>>(
        mut self,
        params: impl IntoIterator<Item = Group>,
    ) -> Self {
        for group in params {
            self.params.push_group(group);
        }
        self
    }

    pub fn with_data(mut self, data: &[u8]) -> Self {
        self.data.extend_from_slice(data);
        self
    }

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dcs<'a> {
    pub prefix: &'a Prefix,
    pub params: Params<'a>,
    pub intermediates: &'a [Inter],
    pub data: &'a [u8],
    pub final_char: &'a St,
}
impl Default for Dcs<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Dcs<'_> {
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

        w.write_all(&[ESC, OSC])?;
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
