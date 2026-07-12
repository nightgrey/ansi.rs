use maybe::Maybe;
use crate::{Inter, CharsExt, Intermediates, Parameters, Final};
use crate::models::sequences::{AsSeq, OscSequence, SequenceKind, SequenceLike, ToSequence};
use crate::{Control, Escape};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscSequence {
    pub intermediates: Intermediates,
    pub final_char: Final,
}

impl EscSequence {
    pub fn with_intermediates<I: TryInto<Inter>>(mut self, intermediates: impl IntoIterator<Item = I>) -> Self {
        self.intermediates.extend(intermediates.into_iter().filter_map(|i| i.try_into().ok()));
        self
    }

    pub fn with_final_char<I: TryInto<Final>>(mut self, final_char: I) -> Self {
        self.final_char = final_char.try_into().unwrap_or_default();
        self
    }
}
impl EscSequence {
    pub fn as_seq(&self) -> Esc<'_> {
        Esc {
            intermediates: &self.intermediates,
            final_char: &self.final_char,
        }
    }
}
impl SequenceLike for EscSequence {
    fn new() -> Self {
        Self {
            intermediates: Intermediates::empty(),
            final_char: Final::None,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Esc
    }
    fn intermediates(&self) -> &[Inter] {
        &self.intermediates
    }
    fn final_char(&self) -> Final {
        self.final_char
    }
}

impl Escape for EscSequence {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Esc<'a> {
    pub intermediates: &'a [Inter],
    pub final_char: &'a Final,
}

impl Esc<'_> {
    pub fn to_sequence(&self) -> EscSequence {
        EscSequence {
            intermediates: Intermediates::from_iter(self.intermediates.iter().copied()),
            final_char: *self.final_char,
        }
    }
}

impl SequenceLike for Esc<'_> {
    fn new() -> Self {
        Self {
            intermediates: &[],
            final_char: &Final::None,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Esc
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates
    }
    fn final_char(&self) -> Final {
        *self.final_char
    }
}

impl Escape for Esc<'_> {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        w.write_all(&[Control::ESC])?;
        w.write_all(self.intermediates.as_bytes())?;
        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }
        Ok(())
    }
}

impl<'a> AsSeq<'a, Esc<'a>> for EscSequence {
    fn as_seq(&'a self) -> Esc<'a> {
        Esc {
            final_char: &self.final_char,
            intermediates: &self.intermediates,
        }
    }
}
impl<'a> ToSequence<'a> for Esc<'a> {
    type Owned = EscSequence;

    fn to_sequence(&'a self) -> Self::Owned {
        EscSequence {
            final_char: *self.final_char,
            intermediates: Intermediates::from_iter(self.intermediates),
        }
    }
}
