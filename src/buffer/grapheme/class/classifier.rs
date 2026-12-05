use crate::{Category, Class, Grapheme};
use icu_properties::props::{
    EastAsianWidth, EmojiPresentation, GeneralCategory, GraphemeClusterBreak,
};
use icu_properties::{
    CodePointMapData, CodePointMapDataBorrowed, CodePointSetData, CodePointSetDataBorrowed,
};
use std::sync::LazyLock;
use unicode_width::UnicodeWidthStr;

pub(crate) struct Classifier {
    /// `General_Category` — the first and cheapest lookup for most code points.
    gc: CodePointMapDataBorrowed<'static, GeneralCategory>,
    /// `East_Asian_Width` — decides the 1-vs-2-cell split.
    eaw: CodePointMapDataBorrowed<'static, EastAsianWidth>,
    /// `Grapheme_Cluster_Break` — consulted only for the composing
    /// `Lo`/`Lm`/`Mc`/`Sk` cases.
    gcb: CodePointMapDataBorrowed<'static, GraphemeClusterBreak>,
    /// `Emoji_Presentation` — the last test, only for wide or regional-indicator
    /// code points.
    ep: CodePointSetDataBorrowed<'static>,
}

impl Classifier {
    /// Width and class of every **Latin-1** code point, resolved at compile time.
    ///
    /// A free `const` rather than a field on [`Classifier`], because this is the hot
    /// path and reaching it through a `LazyLock` means an acquire load, an
    /// initialised-check branch and a pointer hop to read a table the compiler
    /// already has. None of `U+0000..=U+00FF` needs Unicode data, so it must not
    /// touch the lazy state at all.
    ///
    /// # Why it runs past ASCII
    ///
    /// The upper half costs 256 more bytes and removes *five* trie lookups from
    /// every accented Latin character — `é`, `ü`, `ñ`, `å`. That is not an exotic
    /// input: it is most of what non-English Western European text is made of. The
    /// rules up there are short enough to state exactly:
    ///
    /// - `U+0080..=U+009F` are C1 controls (`Cc`) — zero cells.
    /// - `U+00A0` is NBSP (`Zs`) — one cell of whitespace.
    /// - `U+00AD` is SOFT HYPHEN (`Cf`) — zero cells, like every other format character.
    ///   (`unicode-width` calls it 1; this crate does not.)
    /// - Everything else is one cell of text: nothing in Latin-1 is East Asian Wide, combining, or
    ///   emoji-presentation.
    ///
    /// The whole table is duplicated policy, so it is pinned rather than trusted:
    /// `the_latin1_table_agrees_with_the_unicode_tables` checks all 256 entries
    /// against the real property data, and `ascii_agrees_with_of_char` pins
    /// [`Glyph::from_ascii`](crate::Grapheme::from) — which restates the ASCII
    /// half again because it must be callable in `const` — to it.
    pub const LATIN1: [Class; 256] = {
        let mut table = [Class::new(0, Category::Control); 256];
        let mut i = 0;
        while i < 256 {
            let b = i as u8;
            table[i] = if i < 128 {
                if b.is_ascii_control() {
                    Class::new(0, Category::Control)
                } else if b.is_ascii_whitespace() {
                    Class::new(1, Category::Whitespace) // only ' ' reaches here
                } else {
                    Class::new(1, Category::Text)
                }
            } else if i < 0xA0 {
                Class::new(0, Category::Control) // C1
            } else if i == 0xA0 {
                Class::new(1, Category::Whitespace) // NBSP
            } else if i == 0xAD {
                Class::new(0, Category::Combining) // SOFT HYPHEN, a format character
            } else {
                Class::new(1, Category::Text)
            };
            i += 1;
        }
        table
    };

    /// Highest code point answered from [`LATIN1`] alone.
    pub const LATIN1_MAX: u32 = 0xFF;

    /// The blocks holding every `Lo` code point that composes onto its predecessor.
    ///
    /// These letters are `Lo`, the same category as every CJK ideograph, so a
    /// category test alone cannot keep ideographs off the cluster-break trie. Block
    /// membership can, which is what makes `中` cost one trie lookup fewer than the
    /// conjoining jamo it shares a category with.
    ///
    /// Whole blocks rather than the exact code points, deliberately: the extra
    /// entries cost one lookup each on characters nobody draws, and a Unicode update
    /// that fills in a gap inside a block it already uses then needs no change here.
    /// `the_prefilters_never_hide_a_property` fails loudly if an update puts a
    /// composing letter *outside* them.
    pub const COMPOSING_LETTER_BLOCKS: [(u32, u32); 4] = [
        (0x1100, 0x11FF),   // Hangul Jamo — the V and T halves compose
        (0xA960, 0xA97F),   // Hangul Jamo Extended-A
        (0xD7B0, 0xD7FF),   // Hangul Jamo Extended-B
        (0x16D40, 0x16D7F), // Kirat Rai — its vowel signs are Lo and Extend
    ];

    /// Regional indicator symbols — `U+1F1E6..=U+1F1FF`, and a pair of them is a
    /// flag.
    ///
    /// This is the *definition* of the `Regional_Indicator` property rather than a
    /// cached approximation of it, so the range test is not a prefilter in front of
    /// a trie lookup; it replaces one outright.
    pub const REGIONAL_INDICATORS: (u32, u32) = (0x1F1E6, 0x1F1FF);

    /// The two ranges every `Emoji_Presentation` code point lives in.
    ///
    /// `Emoji_Presentation` is a block-local property: the emoji proper
    /// (`U+1F000..=U+1FAFF`) plus the older pictographs scattered through
    /// `U+2300..=U+2BFF`. Everything else that is East Asian Wide — CJK, Hangul,
    /// fullwidth forms — is ruled out without a set probe, which is what keeps the
    /// cost off the largest wide scripts.
    pub const EMOJI_RANGES: [(u32, u32); 2] = [(0x2300, 0x2BFF), (0x1F000, 0x1FAFF)];

    /// The Unicode property data, shared by every caller above.
    ///
    /// Only needed **above** `LATIN1_MAX`. Every entry point tests for Latin-1
    /// first, so ordinary Western text never initialises or dereferences it.
    #[inline]
    pub fn new() -> &'static Self {
        static INSTANCE: LazyLock<Classifier> = LazyLock::new(|| Classifier {
            gc: CodePointMapData::<GeneralCategory>::new(),
            eaw: CodePointMapData::<EastAsianWidth>::new(),
            gcb: CodePointMapData::<GraphemeClusterBreak>::new(),
            ep: CodePointSetData::new::<EmojiPresentation>(),
        });

        &INSTANCE
    }

    /// Width and class of one scalar above Latin-1.
    ///
    /// One [`GeneralCategory`] lookup answers most of the question, and every
    /// later lookup is guarded by what it said. The guards are supersets of the
    /// properties they stand in front of, so a guard that is too generous only
    /// costs a lookup — it can never change an answer.
    ///
    /// # Why `#[inline(never)]`
    ///
    /// Measured. This body is the *slow* path — [`char`] has already answered
    /// every Latin-1 scalar from a table by the time it is called — and it is
    /// big enough that inlining it pushes the table lookup out of the caller.
    /// Keeping it out of line is what lets the ASCII path stay a table index.
    #[inline(never)]
    pub fn char(&self, c: char) -> Class {
        let code = c as u32;
        if code <= Classifier::LATIN1_MAX {
            return Classifier::LATIN1[code as usize];
        }

        let category = self.gc.get(c);
        match category {
            GeneralCategory::Control => return Class::new(0, Category::Control),
            // Cf: ZWSP, word joiner, bidi controls, ZWJ. Zero cells.
            GeneralCategory::Format => return Class::new(0, Category::Combining),
            // `Grapheme_Extend` is defined as `Me + Mn + Other_Grapheme_Extend`,
            // so every one of these is `GCB=Extend` and the trie below could
            // only agree with the category we already have.
            GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark => {
                return Class::new(0, Category::Combining);
            }
            // Above ASCII, `White_Space` is exactly `Zs ∪ Zl ∪ Zp`: the only
            // other white space up here is `U+0085`, which is `Cc` and already
            // returned. So the separate `White_Space` set — a fifth trie, once
            // consulted for every single character — is redundant with a
            // category we always look up anyway.
            //
            // NB this deliberately keeps the pre-existing answer for `U+3000`
            // IDEOGRAPHIC SPACE: whitespace at width 1, even though its East
            // Asian Width is Fullwidth. Width policy is frozen into every minted
            // handle, so changing it is a format break, not a cleanup.
            GeneralCategory::SpaceSeparator
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator => return Class::new(1, Category::Whitespace),
            _ => {}
        }

        if Classifier::may_compose(category, code) {
            match self.gcb.get(c) {
                // Grapheme_Extend: emoji modifiers, the spacing marks in
                // Other_Grapheme_Extend, the halfwidth voiced sound marks.
                GraphemeClusterBreak::Extend => return Class::new(0, Category::Combining),
                // Conjoining jamo compose onto a preceding L.
                GraphemeClusterBreak::V | GraphemeClusterBreak::T => {
                    return Class::new(0, Category::Combining);
                }
                _ => {}
            }
        }

        let wide = matches!(
            self.eaw.get(c),
            EastAsianWidth::Wide | EastAsianWidth::Fullwidth
        );
        // `Emoji_Presentation` sits entirely inside East Asian Wide *plus* the
        // regional indicators, which are the one narrow exception (a lone one is
        // half a flag, so it is not drawn wide). Within that union it lives only
        // in [`EMOJI_RANGES`]. Both guards are supersets of the real property,
        // so anything either one rules out is settled without a set probe.
        let is_emoji = (wide || Classifier::is_regional_indicator(c))
            && Classifier::may_have_emoji_presentation(code)
            && self.ep.contains(c);
        let class = if is_emoji {
            Category::Emoji
        } else {
            Category::Text
        };

        Class::new(if wide { 2 } else { 1 }, class)
    }

    /// Width and class of a multi-scalar cluster.
    ///
    /// `#[inline(never)]`, like [`char_impl`](Self::char) and for the same
    /// reason.
    #[inline(never)]
    pub fn str(&self, s: &str) -> Class {
        const ZWJ: char = '\u{200D}';
        const VS16: char = '\u{FE0F}';
        const VS15: char = '\u{FE0E}';

        let mut chars = s.chars();
        // An empty cluster is a caller bug, not a combining mark.
        let Some(base) = chars.next() else {
            return Class::new(0, Category::Control);
        };

        let metrics = self.char(base);
        if base.len_utf8() == s.len() {
            return metrics;
        }

        // Two regional indicators are a flag; a lone one is a letter.
        let mut regional_indicator = Classifier::is_regional_indicator(base);
        let mut vs15 = false;

        for c in chars {
            match c {
                // A ZWJ sequence or explicit emoji presentation renders as one
                // double-width glyph regardless of the base's width table.
                ZWJ | VS16 => return Class::new(2, Category::Emoji),
                VS15 => vs15 = true,
                _ if regional_indicator && Classifier::is_regional_indicator(c) => {
                    return Class::new(2, Category::Emoji);
                }
                _ => regional_indicator = false,
            }
        }

        // VS15 only means something for a base that *defaults* to emoji
        // presentation; after a narrow text base it's a no-op, and it must not
        // narrow a genuinely wide CJK base.
        if vs15 && metrics.category() == Category::Emoji {
            return Class::new(1, Category::Text);
        }

        metrics
    }

    /// Width of one scalar.
    #[inline]
    pub fn char_width(&self, c: char) -> u8 {
        let code = c as u32;
        if code <= Classifier::LATIN1_MAX {
            return Classifier::LATIN1[code as usize].display_width();
        }
        self.char_width_slow(c)
    }

    #[inline(never)]
    fn char_width_slow(&self, c: char) -> u8 {
        let code = c as u32;
        let category = self.gc.get(c);
        match category {
            GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::NonspacingMark
            | GeneralCategory::EnclosingMark => return 0,
            GeneralCategory::SpaceSeparator
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator => return 1,
            _ => {}
        }

        if Classifier::may_compose(category, code) {
            match self.gcb.get(c) {
                GraphemeClusterBreak::Extend
                | GraphemeClusterBreak::V
                | GraphemeClusterBreak::T => return 0,
                _ => {}
            }
        }

        // Width is strictly determined by East Asian Width.
        // We completely skip the Emoji_Presentation set probe here.
        let wide = matches!(
            self.eaw.get(c),
            EastAsianWidth::Wide | EastAsianWidth::Fullwidth
        );
        if wide { 2 } else { 1 }
    }

    /// Category of one scalar.
    #[inline]
    pub fn char_category(&self, c: char) -> Category {
        let code = c as u32;
        if code <= Classifier::LATIN1_MAX {
            return Classifier::LATIN1[code as usize].category();
        }
        self.char_category_slow(c)
    }

    #[inline(never)]
    fn char_category_slow(&self, c: char) -> Category {
        let code = c as u32;
        let category = self.gc.get(c);
        match category {
            GeneralCategory::Control => return Category::Control,
            GeneralCategory::Format
            | GeneralCategory::NonspacingMark
            | GeneralCategory::EnclosingMark => return Category::Combining,
            GeneralCategory::SpaceSeparator
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator => return Category::Whitespace,
            _ => {}
        }

        if Classifier::may_compose(category, code) {
            match self.gcb.get(c) {
                GraphemeClusterBreak::Extend
                | GraphemeClusterBreak::V
                | GraphemeClusterBreak::T => return Category::Combining,
                _ => {}
            }
        }

        let wide = matches!(
            self.eaw.get(c),
            EastAsianWidth::Wide | EastAsianWidth::Fullwidth
        );
        let is_emoji = (wide || Classifier::is_regional_indicator(c))
            && Classifier::may_have_emoji_presentation(code)
            && self.ep.contains(c);

        if is_emoji {
            Category::Emoji
        } else {
            Category::Text
        }
    }

    /// Width of a multi-scalar cluster.
    #[inline]
    pub fn str_width(&self, s: &str) -> u8 {
        let bytes = s.as_bytes();
        match bytes {
            [b] if b.is_ascii() => return Classifier::LATIN1[*b as usize].display_width(),
            [] => return 0,
            [lead @ (0xC2 | 0xC3), tail] => {
                let code = ((u32::from(*lead) & 0x1F) << 6) | (u32::from(*tail) & 0x3F);
                return Classifier::LATIN1[code as usize].display_width();
            }
            _ => self.str_width_slow(s),
        }
    }

    #[inline(never)]
    fn str_width_slow(&self, s: &str) -> u8 {
        const ZWJ: char = '\u{200D}';
        const VS16: char = '\u{FE0F}';
        const VS15: char = '\u{FE0E}';

        let mut chars = s.chars();
        let Some(base) = chars.next() else {
            return 0;
        };

        let base_width = self.char_width(base);
        if base.len_utf8() == s.len() {
            return base_width;
        }

        let mut regional_indicator = Classifier::is_regional_indicator(base);
        let mut has_vs15 = false;

        for c in chars {
            match c {
                ZWJ | VS16 => return 2,
                VS15 => has_vs15 = true,
                _ if regional_indicator && Classifier::is_regional_indicator(c) => return 2,
                _ => regional_indicator = false,
            }
        }

        // Micro-optimization: Only pay for the category lookup if VS15 is actually present.
        if has_vs15 {
            let base_category = self.char_category(base);
            if base_category == Category::Emoji {
                return 1;
            }
        }

        base_width
    }

    /// Category of a multi-scalar cluster.
    #[inline]
    pub fn str_category(&self, s: &str) -> Category {
        let bytes = s.as_bytes();
        match bytes {
            [b] if b.is_ascii() => return Classifier::LATIN1[*b as usize].category(),
            [] => return Category::Control,
            [lead @ (0xC2 | 0xC3), tail] => {
                let code = ((u32::from(*lead) & 0x1F) << 6) | (u32::from(*tail) & 0x3F);
                return Classifier::LATIN1[code as usize].category();
            }
            _ => self.str_category_slow(s),
        }
    }

    #[inline(never)]
    fn str_category_slow(&self, s: &str) -> Category {
        const ZWJ: char = '\u{200D}';
        const VS16: char = '\u{FE0F}';
        const VS15: char = '\u{FE0E}';

        let mut chars = s.chars();
        let Some(base) = chars.next() else {
            return Category::Control;
        };

        let base_category = self.char_category(base);
        if base.len_utf8() == s.len() {
            return base_category;
        }

        let mut regional_indicator = Classifier::is_regional_indicator(base);
        let mut has_vs15 = false;

        for c in chars {
            match c {
                ZWJ | VS16 => return Category::Emoji,
                VS15 => has_vs15 = true,
                _ if regional_indicator && Classifier::is_regional_indicator(c) => {
                    return Category::Emoji;
                }
                _ => regional_indicator = false,
            }
        }

        if has_vs15 && base_category == Category::Emoji {
            return Category::Text;
        }

        base_category
    }

    /// Can `code` still turn out to be `Extend`, `V` or `T` once its category has
    /// failed to settle the question?
    ///
    /// A prefilter in front of the `Grapheme_Cluster_Break` trie, and a superset of
    /// the real answer: saying `true` too often costs one lookup, never a wrong
    /// classification.
    ///
    /// `Grapheme_Extend` is `Me + Mn + Other_Grapheme_Extend`, plus `Emoji_Modifier`
    /// for the cluster-break property. [`Classifier::char`] has already
    /// returned for `Me`, `Mn`, `Cf` and the separators, which leaves the emoji
    /// modifiers (`Sk`), the `Other_Grapheme_Extend` spacing marks (`Mc`), the
    /// halfwidth voiced sound marks (`Lm`) — and the composing letters (`Lo`), which
    /// are the conjoining jamo plus the Kirat Rai vowel signs.
    ///
    /// `Lo` is also the category of every CJK ideograph, so it is narrowed to
    /// [`COMPOSING_LETTER_BLOCKS`]: that is what stops `中` from probing a trie whose
    /// answer for it is a foregone conclusion.
    #[inline]
    const fn may_compose(category: GeneralCategory, code: u32) -> bool {
        match category {
            GeneralCategory::SpacingMark
            | GeneralCategory::ModifierSymbol
            | GeneralCategory::ModifierLetter => true,
            GeneralCategory::OtherLetter => Classifier::is_composing_letter_block(code),
            _ => false,
        }
    }

    #[inline]
    const fn is_composing_letter_block(code: u32) -> bool {
        let mut i = 0;
        while i < Classifier::COMPOSING_LETTER_BLOCKS.len() {
            let (first, last) = Classifier::COMPOSING_LETTER_BLOCKS[i];
            if first <= code && code <= last {
                return true;
            }
            i += 1;
        }
        false
    }

    /// Can `code` be `Emoji_Presentation`? A superset in front of the set probe.
    #[inline]
    const fn may_have_emoji_presentation(code: u32) -> bool {
        let mut i = 0;
        while i < Classifier::EMOJI_RANGES.len() {
            let (first, last) = Classifier::EMOJI_RANGES[i];
            if first <= code && code <= last {
                return true;
            }
            i += 1;
        }
        false
    }

    #[inline]
    const fn is_regional_indicator(c: char) -> bool {
        let (first, last) = Classifier::REGIONAL_INDICATORS;
        let code = c as u32;
        first <= code && code <= last
    }
}

#[cfg(test)]
mod tests {
    use icu_properties::props::WhiteSpace;

    use super::*;
    use crate::{Classification, Grapheme};

    /// Every code point, assigned or not. The property data answers for all of
    /// them, and an unassigned one is exactly the case a hand-written range
    /// guard is most likely to get wrong.
    fn all_chars() -> impl Iterator<Item = char> {
        (0u32..=0x0010_FFFF).filter_map(char::from_u32)
    }

    /// The classifier as it stood before any prefilter existed: five
    /// unconditional lookups, no tables above ASCII, in the original order.
    ///
    /// This is the oracle. Every fast path added since is an optimisation of
    /// *this* function and must return exactly what it returns — the width and
    /// class are frozen into each minted handle, and two spellings of one
    /// scalar disagreeing here mints two unequal `u32`s for the same glyph,
    /// which silently breaks cell diffing.
    fn reference(c: char) -> Class {
        let ws = CodePointSetData::new::<WhiteSpace>();
        let this = Classifier::new();

        if c.is_ascii() {
            return Class::from(c as u8);
        }
        match this.gc.get(c) {
            GeneralCategory::Control => return Class::new(0, Category::Control),
            GeneralCategory::Format => return Class::new(0, Category::Combining),
            _ => {}
        }
        if ws.contains(c) {
            return Class::new(1, Category::Whitespace);
        }
        match this.gcb.get(c) {
            GraphemeClusterBreak::Extend => return Class::new(0, Category::Combining),
            GraphemeClusterBreak::V | GraphemeClusterBreak::T => {
                return Class::new(0, Category::Combining);
            }
            _ => {}
        }
        let width = match this.eaw.get(c) {
            EastAsianWidth::Wide | EastAsianWidth::Fullwidth => 2,
            _ => 1,
        };
        let class = if this.ep.contains(c) {
            Category::Emoji
        } else {
            Category::Text
        };
        Class::new(width, class)
    }

    /// The whole justification for the guards, checked against the whole code
    /// space rather than against a handful of examples.
    #[test]
    fn the_fast_paths_agree_with_the_slow_ones() {
        for c in all_chars() {
            assert_eq!(Class::from(c), reference(c), "U+{:04X}", c as u32);
        }
    }

    /// Each guard states a containment about the Unicode data itself. Checking
    /// them separately means a future data update reports *which* assumption
    /// broke, rather than only that some code point now classifies differently.
    #[test]
    fn the_prefilters_never_hide_a_property() {
        let this = Classifier::new();
        let ws = CodePointSetData::new::<WhiteSpace>();

        for c in all_chars() {
            let code = c as u32;
            let category = this.gc.get(c);
            let cluster_break = this.gcb.get(c);

            // Above ASCII, and once `Cc` and `Cf` have been returned, a
            // character is white space exactly when its category is one of the
            // separators — so the dedicated `White_Space` set, a fifth trie
            // consulted for every character, carried no information the
            // category lookup did not already have.
            if code > 0x7F
                && !matches!(category, GeneralCategory::Control | GeneralCategory::Format)
            {
                assert_eq!(
                    ws.contains(c),
                    matches!(
                        category,
                        GeneralCategory::SpaceSeparator
                            | GeneralCategory::LineSeparator
                            | GeneralCategory::ParagraphSeparator
                    ),
                    "White_Space vs. General_Category at U+{code:04X} ({category:?})"
                );
            }

            // Every `Mn`/`Me` is `Grapheme_Extend`, so returning `Combining`
            // straight from the category cannot disagree with the trie.
            if matches!(
                category,
                GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark
            ) {
                assert_eq!(
                    cluster_break,
                    GraphemeClusterBreak::Extend,
                    "Mn/Me is not Extend at U+{code:04X}"
                );
            }

            // Anything the category test did not already settle, and that *is*
            // `Extend`/`V`/`T`, must survive `may_compose`.
            let settled = matches!(
                category,
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::NonspacingMark
                    | GeneralCategory::EnclosingMark
                    | GeneralCategory::SpaceSeparator
                    | GeneralCategory::LineSeparator
                    | GeneralCategory::ParagraphSeparator
            );
            if !settled
                && matches!(
                    cluster_break,
                    GraphemeClusterBreak::Extend
                        | GraphemeClusterBreak::V
                        | GraphemeClusterBreak::T
                )
            {
                assert!(
                    Classifier::may_compose(category, code),
                    "may_compose skips a composing char at U+{code:04X} ({category:?})"
                );
            }

            // `Emoji_Presentation ⊆ Wide ∪ Regional_Indicator`, and inside that
            // union it lives only in `EMOJI_RANGES` — so anything either guard
            // rules out is settled without a set probe.
            if this.ep.contains(c) {
                assert!(
                    matches!(
                        this.eaw.get(c),
                        EastAsianWidth::Wide | EastAsianWidth::Fullwidth
                    ) || Classifier::is_regional_indicator(c),
                    "an Emoji_Presentation char that is neither wide nor a \
                     regional indicator at U+{code:04X}"
                );
                assert!(
                    Classifier::may_have_emoji_presentation(code),
                    "an Emoji_Presentation char outside EMOJI_RANGES at U+{code:04X}"
                );
            }

            // `Regional_Indicator` is a block, not an approximation of one — the
            // range test replaces the lookup rather than guarding it.
            assert_eq!(
                cluster_break == GraphemeClusterBreak::RegionalIndicator,
                Classifier::is_regional_indicator(c),
                "Regional_Indicator at U+{code:04X}"
            );
        }
    }

    /// The Latin-1 half of the table is hand-written policy; this is what keeps
    /// it honest. (The ASCII half is pinned twice over — here and by
    /// `ascii_agrees_with_of_char`.)
    #[test]
    fn the_latin1_table_agrees_with_the_unicode_tables() {
        for code in 0u32..=Classifier::LATIN1_MAX {
            let c = char::from_u32(code).unwrap();
            assert_eq!(
                Classifier::LATIN1[code as usize],
                reference(c),
                "U+{code:04X}"
            );
        }
    }

    /// `of_text` decodes a two-byte Latin-1 scalar itself rather than reaching
    /// for the Unicode data, so it has its own chance to disagree with
    /// `of_char`.
    #[test]
    fn the_two_byte_fast_path_agrees_with_of_char() {
        for code in 0x80u32..=Classifier::LATIN1_MAX {
            let c = char::from_u32(code).unwrap();
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);

            assert_eq!(s.len(), 2);
            assert_eq!(Class::from(&*s), Class::from(c), "U+{code:04X}");
        }
    }

    #[test]
    fn controls_beat_whitespace() {
        // '\n' is both `is_control` and `is_whitespace`; control wins.
        assert_eq!(Class::from('\n'), Class::new(0, Category::Control));
        assert_eq!(Class::from('\t'), Class::new(0, Category::Control));
        assert_eq!(Class::from(' '), Class::new(1, Category::Whitespace));
    }

    #[test]
    fn widths() {
        assert_eq!(Class::from('a'), Class::new(1, Category::Text));
        assert_eq!(Class::from('中'), Class::new(2, Category::Text));
        assert_eq!(Class::from('\u{0301}'), Class::new(0, Category::Combining));
    }

    /// Latin-1 is answered from the table; these are the entries that are not
    /// simply "one cell of text".
    #[test]
    fn latin1_has_more_than_letters_in_it() {
        assert_eq!(Class::from('é'), Class::new(1, Category::Text));
        assert_eq!(Class::from('\u{00A0}'), Class::new(1, Category::Whitespace)); // NBSP
        assert_eq!(Class::from('\u{00AD}'), Class::new(0, Category::Combining)); // SHY
        assert_eq!(Class::from('\u{0085}'), Class::new(0, Category::Control)); // NEL
        assert_eq!(Class::from('\u{0080}'), Class::new(0, Category::Control)); // C1
    }

    #[test]
    fn a_single_scalar_cluster_matches_the_scalar() {
        // The invariant that keeps scalar and interned handles equal.
        for c in ['a', ' ', '中', '🎉', '\u{0301}', '\n', '\t', '\u{85}', 'é'] {
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);
            assert_eq!(Class::from(&*s), Class::from(c), "{c:?}");
        }
    }

    #[test]
    fn zwj_and_vs16_are_wide_emoji() {
        assert_eq!(
            Class::from("👨\u{200D}👩\u{200D}👧"),
            Class::new(2, Category::Emoji)
        );
        assert_eq!(Class::from("☺\u{FE0F}"), Class::new(2, Category::Emoji));
        assert_eq!(Class::from("☺\u{FE0E}"), Class::new(1, Category::Text));
        // A ZWJ after a text-presentation selector still wins: the answer is
        // fixed the moment either emoji marker is seen.
        assert_eq!(
            Class::from("☺\u{FE0E}\u{200D}☺"),
            Class::new(2, Category::Emoji)
        );
    }

    #[test]
    fn a_pair_of_regional_indicators_is_a_flag() {
        assert_eq!(Class::from("🇩🇪"), Class::new(2, Category::Emoji));
        // A lone one is half a flag: `Emoji_Presentation`, but East Asian
        // Neutral, so it takes a single cell.
        assert_eq!(Class::from('\u{1F1E9}'), Class::new(1, Category::Emoji));
    }

    #[test]
    fn combining_cluster_takes_the_base_width() {
        assert_eq!(Class::from("e\u{0301}"), Class::new(1, Category::Text));
        assert_eq!(Class::from("中\u{0301}"), Class::new(2, Category::Text));
    }

    #[test]
    fn an_empty_cluster_is_zero_width() {
        assert_eq!(Class::from(""), Class::new(0, Category::Control));
    }

    /// Conjoining jamo are `Lo`, like every CJK ideograph, and `may_compose`
    /// tells them apart by block. Getting that backwards would either make
    /// ideographs pay for a trie lookup (slow) or make jamo stop composing
    /// (wrong), so both directions are worth a named example.
    #[test]
    fn jamo_compose_and_ideographs_do_not() {
        assert_eq!(Class::from('\u{1161}'), Class::new(0, Category::Combining)); // V
        assert_eq!(Class::from('\u{11A8}'), Class::new(0, Category::Combining)); // T
        assert_eq!(Class::from('\u{1100}'), Class::new(2, Category::Text)); // L, a real cell
        assert_eq!(Class::from('中'), Class::new(2, Category::Text));
    }

    #[test]
    fn ascii_agrees_with_of_class_char() {
        // `Glyph::from_ascii` reads this table directly, but it mints a
        // handle rather than a pair — this pins the tag bits back to the answer.
        for b in 0u8..=127 {
            let c = b as char;
            let g = Grapheme::from(b);
            assert_eq!(
                Class::new(g.display_width(), g.category()),
                Class::from(c),
                "{c:?}"
            );
        }
    }
}
