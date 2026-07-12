use std::str::FromStr;
use crate::{Char, Control, Escape};
use crate::Params;

pub enum SequenceKind {
    Esc,
    Csi,
    Dcs,
    Osc,
}

pub const trait SequenceLike: Escape {
    fn empty() -> Self;
    fn kind(&self) -> SequenceKind;
    
    fn intermediates(&self) -> &[Char];
    fn final_char(&self) -> Option<&Char> {
        None
    }
    fn params(&self) -> Option<Params<'_>>  {
        None
    }
    fn data(&self) -> Option<&[u8]> {
        None
    }

    fn control(&self) -> &[u8] {
        match self.kind() {
            SequenceKind::Esc => &[Control::ESC],
            SequenceKind::Csi => &[Control::ESC, Control::CSI],
            SequenceKind::Dcs => &[Control::ESC, Control::DCS],
            SequenceKind::Osc => &[Control::ESC, Control::OSC],
        }
    }
}

pub const trait AsSeq<'a, Borrowed: ?Sized> {
    /// Borrws a `Seq`.
    fn as_seq(&'a self) -> Borrowed;
}
pub trait ToSequence<'a> {
    /// The resulting type after obtaining an owned sequence.
    type Owned: AsSeq<'a, Self>;

    fn to_sequence(&'a self) -> Self::Owned;
}
