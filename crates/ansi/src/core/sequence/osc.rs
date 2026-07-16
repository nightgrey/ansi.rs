use crate::{
    AnsiCharsExt, AsSeq, Control, DataString, DcsSequence, Escape, Final, Inter, Intermediates,
    Param, Parameters, Params, Prefix, SequenceKind, SequenceLike, St, ToSequence,
};
use maybe::Maybe;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OscSequence {
    pub intermediates: Intermediates,
    pub data: DataString,
    pub final_char: Final,
}
impl OscSequence {
    pub fn new() -> Self {
        Self {
            intermediates: Intermediates::empty(),
            data: DataString::empty(),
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
    fn new() -> Self {
        Self::new()
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Osc
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates.as_slice()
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
}

impl Escape for OscSequence {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Osc<'a> {
    pub intermediates: &'a [Inter],
    pub data: &'a [u8],
    pub final_char: &'a Final,
}

impl SequenceLike for Osc<'_> {
    fn new() -> Self {
        Self {
            intermediates: &[],
            data: &[],
            final_char: &Final::None,
        }
    }
    fn kind(&self) -> SequenceKind {
        SequenceKind::Osc
    }
    fn intermediates(&self) -> &[Inter] {
        self.intermediates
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
}

impl Escape for Osc<'_> {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        w.write_all(&[Control::ESC, Control::OSC])?;
        w.write_all(self.intermediates.as_bytes())?;
        w.write_all(self.data)?;
        if self.final_char.is_some() {
            w.write_all(self.final_char.as_str().as_bytes())?;
        }

        Ok(())
    }
}

impl<'a> AsSeq<'a, Osc<'a>> for OscSequence {
    fn as_seq(&'a self) -> Osc<'a> {
        Osc {
            final_char: &self.final_char,
            intermediates: &self.intermediates,
            data: &self.data,
        }
    }
}
impl<'a> ToSequence<'a> for Osc<'a> {
    type Owned = OscSequence;

    fn to_sequence(&'a self) -> Self::Owned {
        OscSequence {
            final_char: *self.final_char,
            intermediates: Intermediates::from_iter(self.intermediates),
            data: DataString::new(self.data),
        }
    }
}
