use crate::{Control, Escape, Inter, SequenceKind, St};
use crate::{Final, Params, Prefix};

pub const trait SequenceLike: Escape {
    type Borrowed<'a>: SequenceLike where Self: 'a;
    type Owned: SequenceLike;
    
    fn kind(&self) -> SequenceKind;

    fn prefix(&self) -> &Prefix {
        &Prefix::None
    }
    fn intermediates(&self) -> &[Inter] {
        &[]
    }
    fn final_char(&self) -> Final {
        Final::None
    }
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
    
    fn as_seq(&self) -> Self::Borrowed<'_>;
    fn to_sequence(&self) -> Self::Owned;
}
