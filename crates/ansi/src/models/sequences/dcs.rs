use crate::DataString;
use crate::models::sequences::{
    AsSeq, SequenceKind, SequenceLike, ToSequence,
};
use crate::{Char, Control, Escape};
use crate::{Intermediates, Parameters, Params};
use std::io::Write;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceControlString {
    pub intermediates: Intermediates,
    pub params: Parameters,
    pub data: DataString,
    pub final_char: Char,
}

impl SequenceLike for DeviceControlString {
    fn empty() -> Self {
        Self {
            intermediates: Intermediates::empty(),
            params: Parameters::empty(),
            data: DataString::empty(),
            final_char: Char::Null,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Dcs
    }
    fn intermediates(&self) -> &[Char] {
        self.intermediates.as_slice()
    }
    fn final_char(&self) -> Option<&Char> {
        Some(&self.final_char)
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params.as_ref())
    }
    fn data(&self) -> Option<&[u8]> {
        Some(&self.data)
    }
}

impl Escape for DeviceControlString {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dcs<'a> {
    pub intermediates: &'a [Char],
    pub params: Params<'a>,
    pub data: &'a [u8],
    pub final_char: &'a Char,
}

impl SequenceLike for Dcs<'_> {
    fn empty() -> Self {
        Self {
            intermediates: &[],
            params: Params::empty(),
            data: &[],
            final_char: &Char::Null,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Dcs
    }
    fn intermediates(&self) -> &[Char] {
        self.intermediates
    }
    fn final_char(&self) -> Option<&Char> {
        Some(self.final_char)
    }
    fn params(&self) -> Option<Params<'_>> {
        Some(self.params)
    }
    fn data(&self) -> Option<&[u8]> {
        Some(self.data)
    }
}
impl Escape for Dcs<'_> {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        w.write_all(&[Control::ESC, Control::OSC])?;
        w.write_all(self.intermediates.as_bytes())?;
        w.write_escape(self.params)?;
        w.write_all(self.data)?;
        w.write_all(self.final_char.as_str().as_bytes())?;

        Ok(())
    }
}

impl<'a> AsSeq<'a, Dcs<'a>> for DeviceControlString {
    fn as_seq(&'a self) -> Dcs<'a> {
        Dcs {
            final_char: &self.final_char,
            intermediates: &self.intermediates,
            params: self.params.as_ref(),
            data: self.data.as_ref(),
        }
    }
}
impl<'a> ToSequence<'a> for Dcs<'a> {
    type Owned = DeviceControlString;

    fn to_sequence(&'a self) -> Self::Owned {
        DeviceControlString {
            final_char: *self.final_char,
            intermediates: Intermediates::from_iter(self.intermediates),
            params: self.params.to_owned(),
            data: DataString::new(self.data),
        }
    }
}
