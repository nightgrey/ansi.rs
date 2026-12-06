use super::SequenceLike;
use super::{Csi, CsiSequence};
use super::{Dcs, DcsSequence};
use super::{Esc, EscSequence};
use super::{Osc, OscSequence};
use crate::Inter;
use crate::{Escape, Final, Params};
use derive_more::From;
use std::fmt::Debug;
use utils::Variants;

/// The family of a control sequence, i.e. the intro bytes that open it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Variants)]
pub enum SequenceKind {
    /// A bare `ESC` sequence (e.g. `ESC c` — RIS).
    Esc,
    /// A Command Sequence Introducer (`ESC [` — cursor movement, SGR, …).
    Csi,
    /// A Device Control Sequence (`ESC P`, carrying a data string).
    Dcs,
    /// An Operating System Command (`ESC ]`, carrying a data string).
    Osc,
}

/// An owned control sequence, whichever of the four families it belongs to.
///
/// See [`SequenceLike`] for the shared read API; use [`as_seq`](SequenceLike::as_seq)
/// for a zero-copy [`Seq`] view and [`to_sequence`](SequenceLike::to_sequence)
/// to move between the family variants.
#[derive(Debug, Clone, PartialEq, Eq, From, Variants)]
pub enum Sequence {
    /// An [`EscSequence`].
    Esc(EscSequence),
    /// A [`CsiSequence`].
    Csi(CsiSequence),
    /// A [`DcsSequence`].
    Dcs(DcsSequence),
    /// An [`OscSequence`].
    Osc(OscSequence),
}
impl SequenceLike for Sequence {
    type Borrowed<'a>
        = Seq<'a>
    where
        Self: 'a;
    type Owned = Self;
    fn kind(&self) -> SequenceKind {
        match self {
            Self::Esc(seq) => seq.kind(),
            Self::Csi(seq) => seq.kind(),
            Self::Dcs(seq) => seq.kind(),
            Self::Osc(seq) => seq.kind(),
        }
    }
    fn intermediates(&self) -> &[Inter] {
        match self {
            Self::Esc(seq) => seq.intermediates(),
            Self::Csi(seq) => seq.intermediates(),
            Self::Dcs(seq) => seq.intermediates(),
            Self::Osc(seq) => seq.intermediates(),
        }
    }

    fn final_char(&self) -> Final {
        match self {
            Self::Esc(seq) => seq.final_char(),
            Self::Csi(seq) => seq.final_char(),
            Self::Dcs(seq) => seq.final_char(),
            Self::Osc(seq) => seq.final_char(),
        }
    }

    fn params(&self) -> Option<Params<'_>> {
        match self {
            Self::Esc(seq) => seq.params(),
            Self::Csi(seq) => seq.params(),
            Self::Dcs(seq) => seq.params(),
            Self::Osc(seq) => seq.params(),
        }
    }

    fn data(&self) -> Option<&[u8]> {
        match self {
            Self::Esc(seq) => seq.data(),
            Self::Csi(seq) => seq.data(),
            Self::Dcs(seq) => seq.data(),
            Self::Osc(seq) => seq.data(),
        }
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        match self {
            Self::Esc(seq) => Seq::Esc(seq.as_seq()),
            Self::Csi(seq) => Seq::Csi(seq.as_seq()),
            Self::Dcs(seq) => Seq::Dcs(seq.as_seq()),
            Self::Osc(seq) => Seq::Osc(seq.as_seq()),
        }
    }

    fn to_sequence(&self) -> Self::Owned {
        self.clone()
    }
}

impl Escape for Sequence {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        Escape::escape(&self.as_seq(), w)
    }
}

/// A borrowed control sequence, whichever of the four families it belongs to.
///
/// The zero-copy counterpart of [`Sequence`]: fields are references, so a
/// [`Seq`] can be handed out with `as_seq()` and turned back into owned
/// storage with [`to_sequence`](SequenceLike::to_sequence).
#[derive(Debug, Clone, PartialEq, Eq, From)]
pub enum Seq<'a> {
    /// An [`Esc`].
    Esc(Esc<'a>),
    /// A [`Csi`].
    Csi(Csi<'a>),
    /// A [`Dcs`].
    Dcs(Dcs<'a>),
    /// An [`Osc`].
    Osc(Osc<'a>),
}
impl SequenceLike for Seq<'_> {
    type Borrowed<'a>
        = Seq<'a>
    where
        Self: 'a;
    type Owned = Sequence;
    fn kind(&self) -> SequenceKind {
        match self {
            Self::Esc(seq) => seq.kind(),
            Self::Csi(seq) => seq.kind(),
            Self::Dcs(seq) => seq.kind(),
            Self::Osc(seq) => seq.kind(),
        }
    }
    fn intermediates(&self) -> &[Inter] {
        match self {
            Self::Esc(seq) => seq.intermediates(),
            Self::Csi(seq) => seq.intermediates(),
            Self::Dcs(seq) => seq.intermediates(),
            Self::Osc(seq) => seq.intermediates(),
        }
    }

    fn final_char(&self) -> Final {
        match self {
            Self::Esc(seq) => seq.final_char(),
            Self::Csi(seq) => seq.final_char(),
            Self::Dcs(seq) => seq.final_char(),
            Self::Osc(seq) => seq.final_char(),
        }
    }

    fn params(&self) -> Option<Params<'_>> {
        match self {
            Self::Esc(seq) => seq.params(),
            Self::Csi(seq) => seq.params(),
            Self::Dcs(seq) => seq.params(),
            Self::Osc(seq) => seq.params(),
        }
    }

    fn data(&self) -> Option<&[u8]> {
        match self {
            Self::Esc(seq) => seq.data(),
            Self::Csi(seq) => seq.data(),
            Self::Dcs(seq) => seq.data(),
            Self::Osc(seq) => seq.data(),
        }
    }

    fn as_seq(&self) -> Self::Borrowed<'_> {
        self.clone()
    }

    fn to_sequence(&self) -> Self::Owned {
        match self {
            Self::Esc(esc) => Sequence::Esc(esc.to_sequence()),
            Self::Csi(csi) => Sequence::Csi(csi.to_sequence()),
            Self::Dcs(dcs) => Sequence::Dcs(dcs.to_sequence()),
            Self::Osc(osc) => Sequence::Osc(osc.to_sequence()),
        }
    }
}

impl Escape for Seq<'_> {
    fn escape(&self, mut w: &mut dyn std::io::Write) -> std::io::Result<()> {
        use crate::Write;

        match self {
            Seq::Esc(seq) => {
                w.write_escape(seq)?;
            }
            Seq::Csi(seq) => {
                w.write_escape(seq)?;
            }
            Seq::Dcs(seq) => {
                w.write_escape(seq)?;
            }
            Seq::Osc(seq) => {
                w.write_escape(seq)?;
            }
        }

        Ok(())
    }
}
