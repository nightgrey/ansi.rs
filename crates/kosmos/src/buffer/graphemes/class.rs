//! Grapheme classification — the one place width and class policy lives.
//!
//! Every [`Grapheme`](super::Grapheme) is minted from [`classify_char`] or
//! [`classify_cluster`], and the width/class they return is *frozen into the
//! handle*. Two call sites disagreeing here would mint unequal handles for
//! equal text, which silently breaks `PartialEq` on handles — and with it cell
//! diffing, damage tracking and scroll detection. So there are exactly these
//! two functions, and `classify_cluster` delegates to `classify_char` for
//! single-scalar input rather than reimplementing it.

use crate::classifier::GraphemeClassifier;

/// What a grapheme *is*, for the paths that branch on content rather than text.
///
/// Stored in 3 tag bits of a [`Grapheme`](super::Grapheme), so this enum may
/// grow to 8 variants but never beyond — widening it is a format break for
/// every persisted handle.
#[derive(Copy, Hash, Debug)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum GraphemeClass {
    /// Ordinary printable content.
    Text = 0,
    /// Known emoji presentation — a ZWJ sequence or an explicit VS16 selector.
    ///
    /// Deliberately *not* "this is an emoji": recognising a lone emoji scalar
    /// needs an emoji-property table, which this crate does not carry. A bare
    /// `'🎉'` classes as [`Text`](Self::Text) with width 2. Nothing in the
    /// render path branches on this variant; it exists for callers that want
    /// the hint, and it must not be read as exhaustive.
    Emoji = 1,
    /// U+0020 and other blanks. Split out because clear/trim/damage paths
    /// branch on it constantly.
    Whitespace = 2,
    /// C0/C1 control. Rendered as a replacement; never emitted verbatim.
    Control = 3,
    /// Sentinel occupying the second cell of a width-2 grapheme.
    /// Never produced by [`Source`](super::Source); written by the buffer itself.
    Continuation = 4,
    /// A zero-width combining mark standing alone.
    Combining = 5,
}

impl GraphemeClass {
    /// Decode from the handle's 3 tag bits.
    ///
    /// Reserved bit patterns degrade to [`Text`](Self::Text) rather than
    /// panicking: a handle is never untrusted input, and a wrong glyph beats a
    /// panic in the render loop.
    #[inline]
    pub const fn from_bits(bits: u8) -> Self {
        match bits {
            0 => Self::Text,
            1 => Self::Emoji,
            2 => Self::Whitespace,
            3 => Self::Control,
            4 => Self::Continuation,
            5 => Self::Combining,
            _ => Self::Text,
        }
    }
}

const impl From<u8> for GraphemeClass {
    #[inline]
    fn from(bits: u8) -> Self {
        Self::from_bits(bits)
    }
}

const impl From<u32> for GraphemeClass {
    #[inline]
    fn from(bits: u32) -> Self {
        Self::from_bits(bits as u8)
    }
}

impl From<char> for GraphemeClass {
    #[inline]
    fn from(c: char) -> Self {
        GraphemeClassifier::from_char(c).1
    }
}

impl From<&str> for GraphemeClass {
    #[inline]
    fn from(s: &str) -> Self {
        GraphemeClassifier::from_cluster(s).1
    }
}
