use crate::{AnsiChars, Final, Inter, Intermediates};
use crate::{Escape, control::*};
use crate::{SequenceKind, SequenceLike};
use maybe::Maybe;

/// An owned bare `ESC` sequence (no parameters, e.g. `ESC c` — RIS).
///
/// See [`SequenceLike`](crate::SequenceLike) for the shared read API.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EscSequence {
    /// The intermediate bytes, if any.
    pub intermediates: Intermediates,
    /// The final byte that closes the sequence.
    pub final_char: Final,
}

impl EscSequence {
    /// An empty `ESC` sequence.
    pub fn new() -> Self {
        Self {
            intermediates: Intermediates::empty(),
            final_char: Final::None,
        }
    }
    /// Extends the intermediate bytes.
    pub fn with_intermediates<T>(mut self, intermediates: impl IntoIterator<Item = T>) -> Self
    where
        Intermediates: Extend<T>,
    {
        self.intermediates.extend(intermediates);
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
/// A borrowed view of an [`EscSequence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Esc<'a> {
    /// The intermediate bytes, if any.
    pub intermediates: &'a [Inter],
    /// The final byte that closes the sequence.
    pub final_char: &'a Final,
}

impl Default for Esc<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Esc<'_> {
    /// An empty `ESC` view.
    pub fn new() -> Self {
        Self {
            intermediates: &[],
            final_char: &Final::None,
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
        w.write_all(&[ESC])?;
        w.write_all(self.intermediates.as_bytes())?;
        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }
        Ok(())
    }
}
