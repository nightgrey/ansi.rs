use crate::{Escape, Inter, SequenceKind, control::*};
use crate::{Final, Params, Prefix};

/// The shared API of all control sequences, owned or borrowed.
///
/// Every sequence — [`Sequence`](crate::Sequence), its borrowed view
/// [`Seq`](crate::Seq), and the per-family types (`CsiSequence`, `Csi`, …)
/// — implements this trait, so generic code can read any of them uniformly.
pub const trait SequenceLike: Escape {
    /// The borrowed (zero-copy) counterpart of this sequence.
    type Borrowed<'a>: SequenceLike
    where
        Self: 'a;
    /// The owned counterpart of this sequence.
    type Owned: SequenceLike;

    /// Which family this sequence belongs to.
    fn kind(&self) -> SequenceKind;

    /// The private prefix bytes (e.g. `>` or `?`), if any.
    fn prefix(&self) -> &Prefix {
        &Prefix::None
    }
    /// The intermediate bytes (C1 range `0x20..=0x2F`), if any.
    fn intermediates(&self) -> &[Inter] {
        &[]
    }
    /// The final byte that closes the sequence.
    fn final_char(&self) -> Final {
        Final::None
    }
    /// The parameter string, if this family carries one.
    fn params(&self) -> Option<Params<'_>> {
        None
    }
    /// The payload data, if this family carries one (DCS/OSC).
    fn data(&self) -> Option<&[u8]> {
        None
    }

    /// The intro control bytes that open this sequence (e.g. `[ESC, CSI]`).
    fn control(&self) -> &[u8] {
        match self.kind() {
            SequenceKind::Esc => &[ESC],
            SequenceKind::Csi => &[ESC, CSI],
            SequenceKind::Dcs => &[ESC, DCS],
            SequenceKind::Osc => &[ESC, OSC],
        }
    }

    /// Borrows this sequence without copying.
    fn as_seq(&self) -> Self::Borrowed<'_>;
    /// Converts this sequence into its owned counterpart, copying as needed.
    fn to_sequence(&self) -> Self::Owned;
}
