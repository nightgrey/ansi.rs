use crate::core::Parameterized;
use crate::parser::{Action, InlineParser};
use crate::{AnsiCharsExt, Control, Escape, Final, Inter, Intermediates, Param, Parameters, Params, ParseCharError, Prefix, TinyParser};
use crate::{    SequenceKind, SequenceLike};
use derive_more::FromStrError;
use maybe::Maybe;
use std::io::Write;
use std::ops::ControlFlow;
use std::str::FromStr;
use utils::NestedInfallibleMut;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CsiSequence {
    pub prefix: Prefix,
    pub params: Parameters,
    pub intermediates: Intermediates,
    pub final_char: Final,
}

impl CsiSequence {
    pub fn new() -> Self {
        Self {
            prefix: Prefix::None,
            intermediates: Intermediates::empty(),
            params: Parameters::new(),
            final_char: Final::None,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Csi<'a> {
    pub prefix: &'a Prefix,
    pub intermediates: &'a [Inter],
    pub params: Params<'a>,
    pub final_char: &'a Final,
}
impl Csi<'_> {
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
    type Borrowed<'b> = Csi<'b> where Self: 'b;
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

        w.write_all(&[Control::ESC, Control::CSI])?;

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
