use crate::{Control, Escape, Inter};
use crate::{Final, Params, Prefix};

pub enum SequenceKind {
    Esc,
    Csi,
    Dcs,
    Osc,
}

pub const trait SequenceLike: Escape {
    fn new() -> Self;
    fn kind(&self) -> SequenceKind;

    fn prefix(&self) -> &Prefix {
        &Prefix::None
    }
    fn intermediates(&self) -> &[Inter];
    fn final_char(&self) -> Final;
    fn params(&self) -> Option<Params<'_>> {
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
