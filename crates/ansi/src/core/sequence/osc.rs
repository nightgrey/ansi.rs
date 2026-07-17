use crate::{
    AnsiCharsExt, Control, DataString, Escape, Final, Params, SequenceKind, SequenceLike,
};
use maybe::Maybe;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OscSequence {
    pub data: DataString,
    pub final_char: Final,
}
impl OscSequence {
    pub fn new() -> Self {
        Self {
            data: DataString::empty(),
            final_char: Final::None,
        }
    }
    pub fn with_data(mut self, data: &[u8]) -> Self {
        self.data.extend_from_slice(data);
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Osc<'a> {
    pub data: &'a [u8],
    pub final_char: &'a Final,
}

impl Default for Osc<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl Osc<'_> {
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
        w.write_all(&[Control::ESC, Control::OSC])?;
        w.write_all(self.data)?;
        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }

        Ok(())
    }
}
