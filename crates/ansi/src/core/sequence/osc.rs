use crate::{AnsiChars, DataString, Escape, Final, Params, SequenceKind, SequenceLike, control::*};
use maybe::Maybe;

/// An owned Operating System Command (`ESC ]`, terminated by `BEL`/`ST`).
///
/// Carries a data string only — e.g. `ESC ] 2;title ST` (set window title).
/// See [`SequenceLike`](crate::SequenceLike) for the shared read API.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OscSequence {
    /// The payload between the `]` and the terminator.
    pub data: DataString,
    /// The terminator byte that closes the string.
    pub final_char: Final,
}
impl OscSequence {
    /// An empty `OSC` with no data.
    pub fn new() -> Self {
        Self {
            data: DataString::empty(),
            final_char: Final::None,
        }
    }
    /// Extends the payload data.
    pub fn with_data(mut self, data: &[u8]) -> Self {
        self.data.extend_from_slice(data);
        self
    }

    /// Sets the terminator byte, keeping the old one if `final_char`
    /// doesn't convert.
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
impl SequenceLike for OscSequence {
    type Borrowed<'a>
        = Osc<'a>
    where
        Self: 'a;
    type Owned = Self;
    fn kind(&self) -> SequenceKind {
        SequenceKind::Osc
    }

    fn final_char(&self) -> Final {
        self.final_char
    }
    fn params(&self) -> Option<Params<'_>> {
        None
    }
    fn data(&self) -> Option<&[u8]> {
        Some(&self.data)
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        Osc {
            final_char: &self.final_char,
            data: &self.data,
        }
    }

    fn to_sequence(&self) -> Self::Owned {
        self.clone()
    }
}

impl Escape for OscSequence {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}
/// A borrowed view of an [`OscSequence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Osc<'a> {
    /// The payload data.
    pub data: &'a [u8],
    /// The terminator byte.
    pub final_char: &'a Final,
}

impl Default for Osc<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Osc<'_> {
    /// An empty `OSC` view.
    pub fn new() -> Self {
        Self {
            data: &[],
            final_char: &Final::None,
        }
    }
}

impl SequenceLike for Osc<'_> {
    type Borrowed<'a>
        = Osc<'a>
    where
        Self: 'a;
    type Owned = OscSequence;
    fn kind(&self) -> SequenceKind {
        SequenceKind::Osc
    }

    fn final_char(&self) -> Final {
        *self.final_char
    }
    fn params(&self) -> Option<Params<'_>> {
        None
    }
    fn data(&self) -> Option<&[u8]> {
        Some(self.data)
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        self.clone()
    }

    fn to_sequence(&self) -> Self::Owned {
        OscSequence {
            final_char: *self.final_char,
            data: DataString::new(self.data),
        }
    }
}

impl Escape for Osc<'_> {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        w.write_all(&[ESC, OSC])?;
        w.write_all(self.data)?;
        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }

        Ok(())
    }
}
