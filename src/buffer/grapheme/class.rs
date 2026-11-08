//! Grapheme classification — the one place width and class policy lives.
//!
//! Every [`Grapheme`](super::Grapheme) is minted from
//! [`GraphemeClassifier::char`] or [`GraphemeClassifier::str`], and the
//! width/class they return is *frozen into the handle*. Two call sites
//! disagreeing here would mint unequal handles for equal text, which silently
//! breaks `PartialEq` on handles — and with it cell diffing, damage tracking
//! and scroll detection. So there are exactly those two entry points, and the
//! cluster one delegates to the scalar one for single-scalar input rather than
//! reimplementing it.

use super::GraphemeClassifier;

/// What a grapheme *is*, for the paths that branch on content rather than text.
///
/// Stored in 3 tag bits of a [`Grapheme`](super::Grapheme), so this enum may
/// grow to 8 variants but never beyond — widening it is a format break for
/// every persisted handle.
#[derive(Copy, Hash, Debug)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum GraphemeCategory {
    /// Ordinary printable content.
    Text = 0,
    /// Known emoji presentation: a ZWJ sequence, an explicit VS16 selector, a
    /// regional-indicator pair, or a scalar whose Unicode `Emoji_Presentation`
    /// property is set — so a bare `'🎉'` *is* `Emoji`, at width 2.
    ///
    /// Still not quite "this is an emoji", and it must not be read as
    /// exhaustive: `Emoji_Presentation` is the narrower of the two emoji
    /// properties, so a text-presentation scalar like `'☺'` classes as
    /// [`Text`](Self::Text) until a selector says otherwise. Nothing in the
    /// render path branches on this variant; it exists for callers that want
    /// the hint.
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

const impl GraphemeCategory {
    // `const impl` already makes this implicitly `const`; the lint cannot see
    // that and reports it as a candidate.
    #[allow(clippy::missing_const_for_fn)]
    fn from_bits(bits: u32) -> Self {
        match bits {
            1 => Self::Emoji,
            2 => Self::Whitespace,
            3 => Self::Control,
            4 => Self::Continuation,
            5 => Self::Combining,
            // Everything else is text, including 0 (`Text`'s own tag).
            _ => Self::Text,
        }
    }
}

const impl From<u8> for GraphemeCategory {
    #[inline]
    fn from(bits: u8) -> Self {
        Self::from_bits(bits as u32)
    }
}

const impl From<u32> for GraphemeCategory {
    #[inline]
    fn from(bits: u32) -> Self {
        Self::from_bits(bits)
    }
}

impl From<char> for GraphemeCategory {
    #[inline]
    fn from(c: char) -> Self {
        GraphemeClassifier::char(c).1
    }
}

impl From<&str> for GraphemeCategory {
    #[inline]
    fn from(s: &str) -> Self {
        GraphemeClassifier::str(s).1
    }
}
