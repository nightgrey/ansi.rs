use std::ascii::Char;
use crate::{Control, Intermediates, Parameters, Params, Escape};
use crate::DataString;
use crate::models::sequences::traits::SequenceLike;
use crate::models::sequences::{AsSeq, EscapeSequence, Seq, SequenceKind, ToSequence};


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatingSystemCommand {
    pub intermediates: Intermediates,
    pub params: Parameters,
    pub data: DataString,
    pub final_char: Char,
}


impl SequenceLike for OperatingSystemCommand {
    fn empty() -> Self {
        Self {
            intermediates: Intermediates::empty(),
            params: Parameters::empty(),
            data: DataString::empty(),
            final_char: Char::Null,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Osc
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


impl Escape for OperatingSystemCommand {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Osc<'a> {
    pub intermediates: &'a [Char],
    pub params: Params<'a>,
    pub data: &'a [u8],
    pub final_char: &'a Char,
}

impl SequenceLike for Osc<'_> {
    fn empty() -> Self {
        Self {
            intermediates: &[],
            params: Params::empty(),
            data: &[],
            final_char: &Char::Null,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Osc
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


impl Escape for Osc<'_>  {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

                w.write(&[Control::ESC, Control::OSC])?;
                w.write(self.intermediates.as_bytes())?;
                w.write_escape(self.params)?;
                w.write(self.data)?;
                w.write(self.final_char.as_str().as_bytes())?;

        Ok(())
    }
}


impl<'a> AsSeq<'a, Osc<'a>> for OperatingSystemCommand {
    fn as_seq(&'a self) -> Osc<'a> {
        Osc {
            final_char: &self.final_char,
            intermediates: &self.intermediates,
            params: self.params.as_ref(),
            data: &self.data,
        }
    }
}
impl<'a> ToSequence<'a> for Osc<'a> {
    type Owned = OperatingSystemCommand;

    fn to_sequence(&'a self) -> Self::Owned {
        OperatingSystemCommand {
            final_char: *self.final_char,
            intermediates: Intermediates::from_iter(self.intermediates),
            data: DataString::new(self.data),
            params: self.params.to_owned()
        }
    }
}