use crate::{AnsiCharsExt, Final, Inter, Intermediates};
use crate::{Control, Escape};
use crate::{SequenceKind, SequenceLike};
use maybe::Maybe;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EscSequence {
    pub intermediates: Intermediates,
    pub final_char: Final,
}

impl EscSequence {
    pub fn new() -> Self {
        Self {
            intermediates: Intermediates::empty(),
            final_char: Final::None,
        }
    }
    pub fn with_intermediates<T>(mut self, intermediates: impl IntoIterator<Item = T>) -> Self
    where
        Intermediates: Extend<T>,
    {
        self.intermediates.extend(intermediates);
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
impl SequenceLike for EscSequence {
    type Borrowed<'a>
        = Esc<'a>
    where
        Self: 'a;
    type Owned = EscSequence;
    fn kind(&self) -> SequenceKind {
        SequenceKind::Esc
    }
    fn intermediates(&self) -> &[Inter] {
        &self.intermediates
    }
    fn final_char(&self) -> Final {
        self.final_char
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        Esc {
            final_char: &self.final_char,
            intermediates: &self.intermediates,
        }
    }

    fn to_sequence(&self) -> Self::Owned {
        self.clone()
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

impl Default for Esc<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Esc<'_> {
    pub fn new() -> Self {
        Self {
            intermediates: &[],
            final_char: &Final::None,
        }
    }
    pub fn to_sequence(&self) -> EscSequence {
        EscSequence {
            intermediates: Intermediates::from_iter(self.intermediates.iter().copied()),
            final_char: *self.final_char,
        }
    }
}

impl SequenceLike for Esc<'_> {
    type Borrowed<'a>
        = Esc<'a>
    where
        Self: 'a;
    type Owned = EscSequence;
    fn kind(&self) -> SequenceKind {
        SequenceKind::Esc
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates
    }
    fn final_char(&self) -> Final {
        *self.final_char
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        self.clone()
    }

    fn to_sequence(&self) -> Self::Owned {
        EscSequence {
            intermediates: Intermediates::from(self.intermediates),
            final_char: *self.final_char,
        }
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
