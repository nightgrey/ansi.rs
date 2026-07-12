use crate::{Char, Control, DataString, Escape, Write};
use crate::Intermediates;
use crate::models::sequences::{AsSeq, SequenceLike, SequenceKind, ToSequence, DeviceControlString};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscapeSequence {
    pub intermediates: Intermediates,
    pub final_byte: Char,
}

impl EscapeSequence {
    pub fn as_seq(&self) -> Esc<'_> {
        Esc {
            intermediates: &self.intermediates,
            final_char: &self.final_byte,
        }
    }
}
impl SequenceLike for EscapeSequence {
    fn empty() -> Self {
        Self {
            intermediates: Intermediates::empty(),
            final_byte: Char::Null,
        } 
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Esc
    }
    fn intermediates(&self) -> &[Char] {
        &self.intermediates
    }
    fn final_char(&self) -> Option<&Char> {
        Some(&self.final_byte)
    }
}


impl Escape for EscapeSequence {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Esc<'a> {
    pub intermediates: &'a [Char],
    pub final_char: &'a Char,
}

impl Esc<'_> {
    pub fn to_sequence(&self) -> EscapeSequence {
        EscapeSequence {
            intermediates: Intermediates::from_iter(self.intermediates.iter().copied()),
            final_byte: self.final_char.to_owned(),
        }
    }
}

impl SequenceLike for Esc<'_> {
    fn empty() -> Self {
        Self {
            intermediates: &[],
            final_char: &Char::Null,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Esc
    }
    fn intermediates(&self) -> &[Char] {
        self.intermediates
    }
    fn final_char(&self) -> Option<&Char> {
        Some(self.final_char)
    }
}

impl Escape for Esc<'_> {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        w.write_all(&[Control::ESC])?;
        w.write_all(self.intermediates.as_bytes())?;
        w.write_all(self.final_char.as_str().as_bytes())?;
        Ok(())
    }
}

impl<'a> AsSeq<'a, Esc<'a>> for EscapeSequence {
    fn as_seq(&'a self) -> Esc<'a> {
        Esc {
            final_char: &self.final_byte,
            intermediates: &self.intermediates,
        }
    }
}
impl<'a> ToSequence<'a> for Esc<'a> {
    type Owned = EscapeSequence;

    fn to_sequence(&'a self) -> Self::Owned {
        EscapeSequence {
            final_byte: *self.final_char,
            intermediates: Intermediates::from_iter(self.intermediates),
        }
    }
}