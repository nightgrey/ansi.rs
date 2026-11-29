use crate::buffer::Classifier;
use std::hash::Hash;
use utils::bit;
use crate::Grapheme;

/// What a glyph *is*, for the paths that branch on content rather than text.
///
/// # Invariant
///
/// Stored in three tag bits of a [`Glyph`](crate::Grapheme), so this enum may grow
/// to eight variants but never beyond — widening it is a format break for every
/// persisted handle.
///
/// The variants come from four unrelated Unicode properties plus one buffer
/// sentinel, which is why the type is named after what callers use it for
/// rather than after a Unicode concept:
///
/// | Variant | Source |
/// |---|---|
/// | [`Control`](Self::Control) | `General_Category = Cc`, plus `Cf` for the format characters |
/// | [`Combining`](Self::Combining) | `Grapheme_Extend`, plus `Cf`, `Mn`, `Me` |
/// | [`Emoji`](Self::Emoji) | `Emoji_Presentation`, ZWJ, VS16 and flags |
/// | [`Whitespace`](Self::Whitespace) | `Zs`, `Zl`, `Zp` |
/// | [`Continuation`](Self::Continuation) | **not Unicode** — the trailing cell of a wide glyph |
///
/// [`of_char`](crate::grapheme::category::char) is the single authority on which
/// variant a piece of text gets.
#[derive(Clone, Copy, Hash, PartialEq, Debug, Eq)]
#[bit(8)]
pub enum Category {
    /// Ordinary printable content.
    Text = 0,

    /// Known emoji presentation: a ZWJ sequence, an explicit VS16 selector, a
    /// regional-indicator pair, or a scalar whose Unicode `Emoji_Presentation`
    /// property is set — so a bare `'🎉'` *is* `Emoji`, at width 2.
    ///
    /// Not exhaustive: `Emoji_Presentation` is the narrower of the two emoji
    /// properties, so a text-presentation scalar like `'☺'` classes as
    /// [`Text`](Self::Text) until a selector says otherwise. Nothing in the
    /// render path branches on this variant; it exists for callers that want
    /// the hint.
    Emoji = 1,

    /// U+0020 and other blanks. Split out because the clear/trim/damage paths
    /// branch on it constantly.
    Whitespace = 2,

    /// C0/C1 control. Rendered as a replacement; never emitted verbatim.
    Control = 3,

    /// Sentinel occupying the second cell of a width-2 glyph. Never produced by
    /// a [`Source`](crate::Source); written by the buffer itself.
    Continuation = 4,

    /// A zero-width combining mark standing alone.
    Combining = 5,
}

impl Category {
    /// `true` when glyphs of this class paint nothing.
    ///
    /// The same four classes `Cell::is_blank` used to spell out by hand.
    #[inline]
    #[must_use]
    pub const fn is_blank(self) -> bool {
        matches!(
            self,
            Self::Whitespace | Self::Control | Self::Continuation | Self::Combining
        )
    }

    /// `true` when this is the trailing cell of a width-2 grapheme.
    #[inline]
    #[must_use]
    pub const fn is_continuation(&self) -> bool {
        matches!(self, Category::Continuation)
    }

    /// `true` when the grapheme is whitespace.
    #[inline]
    #[must_use]
    pub const fn is_whitespace(&self) -> bool {
        matches!(self, Category::Whitespace)
    }

    /// `true` when the grapheme is a control character.
    #[inline]
    #[must_use]
    pub const fn is_control(&self) -> bool {
        matches!(self, Category::Control)
    }
}
const impl From<Grapheme> for Category {
    fn from(value: Grapheme) -> Self {
        Category::from_bits(
            ((value.into_inner() >> Grapheme::CLASS_SHIFT) & Grapheme::CLASS_MASK) as u8,
        )
    }
}

const impl From<u8> for Category {
    fn from(value: u8) -> Self {
        debug_assert!(value.is_ascii());
        Classifier::LATIN1[value as usize].category()
    }
}

impl From<char> for Category {
    fn from(value: char) -> Self {
        Classifier::new().char_category(value)
    }
}
impl From<&str> for Category {
    fn from(value: &str) -> Self {
        Classifier::new().str_category(value)
    }
}

#[cfg(test)]
mod tests {
    use crate::Category;

    #[test]
    fn bits_round_trip() {
        for class in [
            Category::Text,
            Category::Emoji,
            Category::Whitespace,
            Category::Control,
            Category::Continuation,
            Category::Combining,
        ] {
            assert_eq!(Category::from_bits(class as u8), class);
        }
        // Three tag bits hold six variants, so the two unused patterns are
        // decoded sanely rather than crashing — a handle from a build with
        // more variants renders as text instead of panicking the renderer.
        // (Callers like `Grapheme::category` mask to the low three bits first.)
        assert_eq!(Category::from_bits(6), Category::Text);
        assert_eq!(Category::from_bits(7), Category::Text);
    }

    #[test]
    fn blank_classes() {
        assert!(Category::Whitespace.is_blank());
        assert!(Category::Control.is_blank());
        assert!(Category::Continuation.is_blank());
        assert!(Category::Combining.is_blank());
        assert!(!Category::Text.is_blank());
        assert!(!Category::Emoji.is_blank());
    }
}
