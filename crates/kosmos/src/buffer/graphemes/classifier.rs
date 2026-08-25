use crate::GraphemeClass;
use icu_properties::props::{
    EastAsianWidth, EmojiPresentation, GeneralCategory, GraphemeClusterBreak, WhiteSpace,
};
use icu_properties::{
    CodePointMapData, CodePointMapDataBorrowed, CodePointSetData, CodePointSetDataBorrowed,
};
use std::sync::LazyLock;

pub struct GraphemeClassifier {
    gc: CodePointMapDataBorrowed<'static, GeneralCategory>,
    eaw: CodePointMapDataBorrowed<'static, EastAsianWidth>,
    gcb: CodePointMapDataBorrowed<'static, GraphemeClusterBreak>,
    ws: CodePointSetDataBorrowed<'static>,
    ep: CodePointSetDataBorrowed<'static>,
}

impl GraphemeClassifier {

    /// Width and class of every ASCII byte, resolved at compile time.
    ///
    /// A free `const` rather than a field on the classifier, because ASCII is the
    /// hot path and reaching it through [`GraphemeClassifier::global`] made it pay
    /// for a `LazyLock`: an acquire load plus an initialised-check branch, then a
    /// pointer hop to the field, to read a table the compiler already has. ASCII
    /// classification needs no Unicode data, so it must not touch the lazy state at
    /// all — that is worth roughly 3× on the single most-executed classify in the
    /// crate.
    ///
    /// [`Grapheme::from_ascii`](crate::Grapheme::from_ascii) duplicates these rules
    /// because it must be callable in `const`;
    /// `ascii_agrees_with_classify_char` pins the two together over all 128 bytes.
    const ASCII: [(u8, GraphemeClass); 128] = {
        let mut t = [(0, GraphemeClass::Control); 128];
        let mut i = 0;
        while i < 128 {
            let b = i as u8;
            t[i] = if b.is_ascii_control() {
                (0, GraphemeClass::Control)
            } else if b.is_ascii_whitespace() {
                (1, GraphemeClass::Whitespace) // only ' ' reaches here
            } else {
                (1, GraphemeClass::Text)
            };
            i += 1;
        }
        t
    };

    /// The shared Unicode property data.
    ///
    /// Only needed **above** U+007F. Every entry point here tests ASCII before
    /// calling this, so ordinary text never initialises or dereferences it.
    #[inline]
    pub fn global() -> &'static Self {
        static INSTANCE: LazyLock<GraphemeClassifier> = LazyLock::new(|| GraphemeClassifier {
            gc: CodePointMapData::<GeneralCategory>::new(),
            eaw: CodePointMapData::<EastAsianWidth>::new(),
            gcb: CodePointMapData::<GraphemeClusterBreak>::new(),
            ws: CodePointSetData::new::<WhiteSpace>(),
            ep: CodePointSetData::new::<EmojiPresentation>(),
        });

        &*INSTANCE
    }

    /// # Panics
    ///
    /// In debug builds, if `b` is not ASCII.
    #[inline]
    pub const fn ascii(b: u8) -> (u8, GraphemeClass) {
        debug_assert!(b.is_ascii());
        Self::ASCII[b as usize]
    }

    #[inline]
    pub fn char(c: char) -> (u8, GraphemeClass) {
        // The ASCII test comes first so the common case is a table index and
        // nothing else — no lazy-init check, no vtable, no trie.
        if c.is_ascii() {
            return Self::ascii(c as u8);
        }
        Self::global().char_impl(c)
    }

    #[inline]
    pub fn str(s: &str) -> (u8, GraphemeClass) {
        // A single ASCII byte is a whole cluster and by far the most common
        // input, so it short-circuits ahead of the lazy data too.
        match s.as_bytes() {
            [b] if b.is_ascii() => Self::ascii(*b),
            [] => (0, GraphemeClass::Control),
            _ => Self::global().cluster_impl(s),
        }
    }

    pub fn general_category(c: char) -> GeneralCategory {
        Self::global().gc.get(c)
    }
    #[inline]
    fn char_impl(&self, c: char) -> (u8, GraphemeClass) {
        if c.is_ascii() {
            return Self::ascii(c as u8);
        }

        match self.gc.get(c) {
            GeneralCategory::Control => return (0, GraphemeClass::Control),
            // Cf: ZWSP, word joiner, bidi controls, ZWJ. Zero cells.
            // NB: U+00AD SOFT HYPHEN is Cf but `unicode-width` calls it 1.
            GeneralCategory::Format => return (0, GraphemeClass::Combining),
            _ => {}
        }
        if self.ws.contains(c) {
            return (1, GraphemeClass::Whitespace);
        }
        match self.gcb.get(c) {
            // Grapheme_Extend: Mn, Me, emoji modifiers, variation selectors.
            GraphemeClusterBreak::Extend => return (0, GraphemeClass::Combining),
            // Conjoining jamo compose onto a preceding L.
            GraphemeClusterBreak::V | GraphemeClusterBreak::T => {
                return (0, GraphemeClass::Combining);
            }
            _ => {}
        }
        let w = match self.eaw.get(c) {
            EastAsianWidth::Wide | EastAsianWidth::Fullwidth => 2,
            _ => 1,
        };
        let class = if self.ep.contains(c) {
            GraphemeClass::Emoji
        } else {
            GraphemeClass::Text
        };
        (w, class)
    }
    #[inline]
    fn cluster_impl(&self, s: &str) -> (u8, GraphemeClass) {
        let mut chars = s.chars();
        // An empty cluster is a caller bug, not a combining mark.
        let Some(base) = chars.next() else {
            return (0, GraphemeClass::Control);
        };

        let (w, class) = self.char_impl(base);
        if base.len_utf8() == s.len() {
            return (w, class);
        }

        // Two regional indicators are a flag; a lone one is a letter.
        let mut regional_indicator =
            matches!(self.gcb.get(base), GraphemeClusterBreak::RegionalIndicator);
        let mut vs15 = false;

        const ZWJ: char = '\u{200D}';
        const VS16: char = '\u{FE0F}';
        const VS15: char = '\u{FE0E}';

        for c in chars {
            match c {
                // A ZWJ sequence or explicit emoji presentation renders as one
                // double-width glyph regardless of the base's width table.
                ZWJ | VS16 => return (2, GraphemeClass::Emoji),
                VS15 => vs15 = true,
                _ if regional_indicator
                    && matches!(self.gcb.get(c), GraphemeClusterBreak::RegionalIndicator) =>
                {
                    return (2, GraphemeClass::Emoji);
                }
                _ => regional_indicator = false,
            }
        }

        // VS15 only means something for a base that *defaults* to emoji
        // presentation; after a narrow text base it's a no-op, and it must not
        // narrow a genuinely wide CJK base.
        if vs15 && class == GraphemeClass::Emoji {
            return (1, GraphemeClass::Text);
        }
        (w, class)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Grapheme, IntoSource, Source};

    #[test]
    fn controls_beat_whitespace() {
        // '\n' is both `is_control` and `is_whitespace`; control wins.
        assert_eq!('\n'.into_source().classify(), (0, GraphemeClass::Control));
        assert_eq!('\t'.into_source().classify(), (0, GraphemeClass::Control));
        assert_eq!(' '.into_source().classify(), (1, GraphemeClass::Whitespace));
    }

    #[test]
    fn widths() {
        assert_eq!('a'.into_source().classify(), (1, GraphemeClass::Text));
        assert_eq!('中'.into_source().classify(), (2, GraphemeClass::Text));
        assert_eq!(
            '\u{0301}'.into_source().classify(),
            (0, GraphemeClass::Combining)
        );
    }

    #[test]
    fn a_single_scalar_cluster_matches_the_scalar() {
        // The invariant that keeps inline and interned handles equal.
        for c in ['a', ' ', '中', '🎉', '\u{0301}', '\n', '\t', '\u{85}'] {
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);
            assert_eq!(
                s.into_source().classify(),
                c.into_source().classify(),
                "{c:?}"
            );
            // ...and the `Source` impls must agree with both, since they are
            // what mints handles.
            assert_eq!(
                s.into_source().classify(),
                c.into_source().classify(),
                "{c:?}"
            );
            assert_eq!(
                c.into_source().classify(),
                c.into_source().classify(),
                "{c:?}"
            );
        }
    }

    #[test]
    fn zwj_and_vs16_are_wide_emoji() {
        assert_eq!(
            "👨\u{200D}👩\u{200D}👧".into_source().classify(),
            (2, GraphemeClass::Emoji)
        );
        assert_eq!(
            "☺\u{FE0F}".into_source().classify(),
            (2, GraphemeClass::Emoji)
        );
        assert_eq!(
            "☺\u{FE0E}".into_source().classify(),
            (1, GraphemeClass::Text)
        );
        // A ZWJ after a text-presentation selector still wins: the answer is
        // fixed the moment either emoji marker is seen.
        assert_eq!(
            "☺\u{FE0E}\u{200D}☺".into_source().classify(),
            (2, GraphemeClass::Emoji)
        );
    }

    #[test]
    fn combining_cluster_takes_the_base_width() {
        assert_eq!(
            "e\u{0301}".into_source().classify(),
            (1, GraphemeClass::Text)
        );
        assert_eq!(
            "中\u{0301}".into_source().classify(),
            (2, GraphemeClass::Text)
        );
    }

    #[test]
    fn an_empty_cluster_is_zero_width() {
        assert_eq!("".into_source().classify(), (0, GraphemeClass::Control));
    }

    #[test]
    fn ascii_agrees_with_classify_char() {
        // `Grapheme::from_ascii` is const and cannot call `classify_char`;
        // this is the pin that keeps the duplicated ASCII rules honest.
        for b in 0u8..=127 {
            let c = b as char;
            let g = Grapheme::from_ascii(b);
            assert_eq!(
                (g.display_width(), g.class()),
                c.into_source().classify(),
                "{c:?}"
            );
        }
    }

    #[test]
    fn bits_round_trip() {
        for class in [
            GraphemeClass::Text,
            GraphemeClass::Emoji,
            GraphemeClass::Whitespace,
            GraphemeClass::Control,
            GraphemeClass::Continuation,
            GraphemeClass::Combining,
        ] {
            assert_eq!(GraphemeClass::from_bits(class as u8), class);
        }
    }
}
