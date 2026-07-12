use std::ascii::Char;
use derive_more::{From};
use super::{AsSeq, SequenceLike, SequenceKind, ToSequence};
use super::{ControlSequence, Csi};
use super::{Dcs, DeviceControlString};
use super::{Esc, EscapeSequence};
use super::{OperatingSystemCommand, Osc};
use crate::{Escape, Params};

#[derive(Debug, Clone, PartialEq, Eq, From)]
pub enum Sequence {
    Esc(EscapeSequence),
    Csi(ControlSequence),
    Dcs(DeviceControlString),
    Osc(OperatingSystemCommand),
}
impl SequenceLike for Sequence {
    fn empty() -> Self {
        Self::Esc(EscapeSequence::empty())
    }
    fn kind(&self) -> SequenceKind {
        match self {
            Self::Esc(seq) => seq.kind(),
            Self::Csi(seq) => seq.kind(),
            Self::Dcs(seq) => seq.kind(),
            Self::Osc(seq) => seq.kind(),
        }
    }
    fn intermediates(&self) -> &[Char] {
        match self {
            Self::Esc(seq) => seq.intermediates(),
            Self::Csi(seq) => seq.intermediates(),
            Self::Dcs(seq) => seq.intermediates(),
            Self::Osc(seq) => seq.intermediates(),
        }
    }


    fn final_char(&self) -> Option<&Char> {
        match self {
            Self::Esc(seq) => seq.final_char(),
            Self::Csi(seq) => seq.final_char(),
            Self::Dcs(seq) => seq.final_char(),
            Self::Osc(seq) => seq.final_char(),
        }
    }

    fn params(&self) -> Option<Params<'_>> {
        match self {
            Self::Esc(seq) => seq.params(),
            Self::Csi(seq) => seq.params(),
            Self::Dcs(seq) => seq.params(),
            Self::Osc(seq) => seq.params(),
        }
    }

    fn data(&self) -> Option<&[u8]> {
        match self {
            Self::Esc(seq) => seq.data(),
            Self::Csi(seq) => seq.data(),
            Self::Dcs(seq) => seq.data(),
            Self::Osc(seq) => seq.data(),
        }
    }
}

impl<'a> AsSeq<'a, Seq<'a>> for Sequence {
    fn as_seq(&'a self) -> Seq<'a> {
        match self{
            Self::Esc(esc) => Seq::Esc(esc.as_seq()),
            Self::Csi(csi) => Seq::Csi(csi.as_seq()),
            Self::Dcs(dcs) => Seq::Dcs(dcs.as_seq()),
            Self::Osc(osc) => Seq::Osc(osc.as_seq())
        }
    }
}

impl Escape for Sequence  {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, From)]
pub enum Seq<'a> {
    Esc(Esc<'a>),
    Csi(Csi<'a>),
    Dcs(Dcs<'a>),
    Osc(Osc<'a>),
}
impl SequenceLike for Seq<'_> {
    fn empty() -> Self {
        Self::Esc(Esc::empty())
    }

    fn kind(&self) -> SequenceKind {
        match self {
            Self::Esc(seq) => seq.kind(),
            Self::Csi(seq) => seq.kind(),
            Self::Dcs(seq) => seq.kind(),
            Self::Osc(seq) => seq.kind(),
        }
    }
    fn intermediates(&self) -> &[Char] {
        match self {
            Self::Esc(seq) => seq.intermediates(),
            Self::Csi(seq) => seq.intermediates(),
            Self::Dcs(seq) => seq.intermediates(),
            Self::Osc(seq) => seq.intermediates(),
        }
    }


    fn final_char(&self) -> Option<&Char> {
        match self {
            Self::Esc(seq) => seq.final_char(),
            Self::Csi(seq) => seq.final_char(),
            Self::Dcs(seq) => seq.final_char(),
            Self::Osc(seq) => seq.final_char(),
        }
    }

    fn params(&self) -> Option<Params<'_>> {
        match self {
            Self::Esc(seq) => seq.params(),
            Self::Csi(seq) => seq.params(),
            Self::Dcs(seq) => seq.params(),
            Self::Osc(seq) => seq.params(),
        }
    }

    fn data(&self) -> Option<&[u8]> {
        match self {
            Self::Esc(seq) => seq.data(),
            Self::Csi(seq) => seq.data(),
            Self::Dcs(seq) => seq.data(),
            Self::Osc(seq) => seq.data(),
        }
    }
}

impl<'a> ToSequence<'a> for Seq<'a> {
    type Owned = Sequence;
    fn to_sequence(&'a self) -> Self::Owned {
        match self {
            Self::Esc(esc) => Sequence::Esc(esc.to_sequence()),
            Self::Csi(csi) => Sequence::Csi(csi.to_sequence()),
            Self::Dcs(dcs) => Sequence::Dcs(dcs.to_sequence()),
            Self::Osc(osc) => Sequence::Osc(osc.to_sequence())
        }
    }
}

impl Escape for Seq<'_>  {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        match self {
            Seq::Esc(seq) => {
                w.write_escape(seq)?;
            }
            Seq::Csi(seq) => {
                w.write_escape(seq)?;
            },
            Seq::Dcs(seq) => {
                w.write_escape(seq)?;
            },
            Seq::Osc(seq) => {
                w.write_escape(seq)?;
            }
        };

        Ok(())
    }
}
