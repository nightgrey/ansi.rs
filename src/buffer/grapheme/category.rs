use icu_properties::props::{
    EastAsianWidth, EmojiPresentation, GeneralCategory, GraphemeClusterBreak,
};
use icu_properties::{
    CodePointMapData, CodePointMapDataBorrowed, CodePointSetData, CodePointSetDataBorrowed,
};
use std::sync::LazyLock;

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

/// Highest code point answered from [`GraphemeClassifier::LATIN1`] alone.
const LATIN1_MAX: u32 = 0xFF;

/// The blocks holding every `Lo` code point that composes onto its predecessor.
///
/// These letters are `Lo`, the same category as every CJK ideograph, so a
/// category test alone cannot keep ideographs off the cluster-break trie. Block
/// membership can, which is what makes `中` cost one trie lookup fewer than the
/// conjoining jamo it shares a category with.
///
/// Whole blocks rather than the exact code points, deliberately: the extra
/// entries cost one lookup each on characters nobody draws, and a Unicode
/// update that fills in a gap inside a block it already uses then needs no
/// change here. `the_prefilters_never_hide_a_property` walks the whole code
/// space and fails loudly if an update puts a composing letter *outside* them —
/// which is how Kirat Rai got into this list, having been assumed absent.
const COMPOSING_LETTER_BLOCKS: [(u32, u32); 4] = [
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
const REGIONAL_INDICATORS: (u32, u32) = (0x1F1E6, 0x1F1FF);

/// The two ranges every `Emoji_Presentation` code point lives in.
///
/// `Emoji_Presentation` is a block-local property: the emoji proper
/// (`U+1F000..=U+1FAFF`) plus the older pictographs scattered through
/// `U+2300..=U+2BFF`. Everything else that is East Asian Wide — CJK, Hangul,
/// fullwidth forms — is ruled out without a set probe, which is what keeps the
/// cost off the largest wide scripts. `the_prefilters_never_hide_a_property`
/// walks the code space and fails if a Unicode update puts an emoji elsewhere.
const EMOJI_RANGES: [(u32, u32); 2] = [(0x2300, 0x2BFF), (0x1F000, 0x1FAFF)];

/// The single authority on a grapheme's display width and
/// [`GraphemeCategory`].
///
/// Every source shape — `char`, `str`, a handle, a cluster — routes its
/// classification through here, so equal text always classifies equally and
/// the width/class policy lives in one place.
pub struct GraphemeClassifier {
    /// `General_Category` — the first and cheapest lookup for most code points.
    gc: CodePointMapDataBorrowed<'static, GeneralCategory>,
    /// `East_Asian_Width` — decides the 1-vs-2-cell split.
    eaw: CodePointMapDataBorrowed<'static, EastAsianWidth>,
    /// `Grapheme_Cluster_Break` — consulted only for the composing `Lo`/`Lm`/`Mc`/`Sk` cases.
    gcb: CodePointMapDataBorrowed<'static, GraphemeClusterBreak>,
    /// `Emoji_Presentation` — the last test, only for wide or regional-indicator code points.
    ep: CodePointSetDataBorrowed<'static>,
}

impl GraphemeClassifier {
    /// Width and class of every **Latin-1** code point, resolved at compile time.
    ///
    /// A free `const` rather than a field on the classifier, because this is the
    /// hot path and reaching it through [`GraphemeClassifier::global`] made it
    /// pay for a `LazyLock`: an acquire load plus an initialised-check branch,
    /// then a pointer hop to the field, to read a table the compiler already
    /// has. None of `U+0000..=U+00FF` needs Unicode data, so it must not touch
    /// the lazy state at all — worth roughly 3× on the single most-executed
    /// classify in the crate.
    ///
    /// # Why it runs past ASCII
    ///
    /// The upper half costs 256 more bytes and removes *five* trie lookups from
    /// every accented Latin character — `é`, `ü`, `ñ`, `å`. That is not an exotic
    /// input: it is most of what non-English Western European text is made of,
    /// and it measured 17.7ns against ASCII's 0.2ns purely because the code
    /// point happened to sit one byte higher. The rules up there are short
    /// enough to state exactly:
    ///
    /// - `U+0080..=U+009F` are C1 controls (`Cc`) — zero cells.
    /// - `U+00A0` is NBSP (`Zs`) — one cell of whitespace.
    /// - `U+00AD` is SOFT HYPHEN (`Cf`) — zero cells, like every other format
    ///   character. (`unicode-width` calls it 1; this crate does not.)
    /// - Everything else is one cell of text: nothing in Latin-1 is East Asian
    ///   Wide, combining, or emoji-presentation.
    ///
    /// The whole table is duplicated policy, so it is pinned rather than
    /// trusted: `the_latin1_table_agrees_with_the_unicode_tables` checks all 256
    /// entries against the real property data, and
    /// [`Grapheme::from_ascii`](crate::Grapheme::from_ascii) — which restates the
    /// ASCII half again because it must be callable in `const` — is pinned to it
    /// by `ascii_agrees_with_classify_char`.
    const LATIN1: [(u8, GraphemeCategory); 256] = {
        let mut t = [(0, GraphemeCategory::Control); 256];
        let mut i = 0;
        while i < 256 {
            let b = i as u8;
            t[i] = if i < 128 {
                if b.is_ascii_control() {
                    (0, GraphemeCategory::Control)
                } else if b.is_ascii_whitespace() {
                    (1, GraphemeCategory::Whitespace) // only ' ' reaches here
                } else {
                    (1, GraphemeCategory::Text)
                }
            } else if i < 0xA0 {
                (0, GraphemeCategory::Control) // C1
            } else if i == 0xA0 {
                (1, GraphemeCategory::Whitespace) // NBSP
            } else if i == 0xAD {
                (0, GraphemeCategory::Combining) // SOFT HYPHEN, a format character
            } else {
                (1, GraphemeCategory::Text)
            };
            i += 1;
        }
        t
    };

    /// The shared Unicode property data.
    ///
    /// Only needed **above** `LATIN1_MAX`. Every entry point here tests for
    /// Latin-1 before calling this, so ordinary Western text never initialises
    /// or dereferences it.
    #[inline]
    pub fn global() -> &'static Self {
        static INSTANCE: LazyLock<GraphemeClassifier> = LazyLock::new(|| GraphemeClassifier {
            gc: CodePointMapData::<GeneralCategory>::new(),
            eaw: CodePointMapData::<EastAsianWidth>::new(),
            gcb: CodePointMapData::<GraphemeClusterBreak>::new(),
            ep: CodePointSetData::new::<EmojiPresentation>(),
        });

        &INSTANCE
    }

    /// The width and class of one ASCII byte, answered from the table.
    ///
    /// # Panics
    ///
    /// In debug builds, if `b` is not ASCII.
    #[inline]
    pub const fn ascii(b: u8) -> (u8, GraphemeCategory) {
        debug_assert!(b.is_ascii());
        Self::LATIN1[b as usize]
    }

    /// The width and class of one scalar.
    ///
    /// Latin-1 scalars are answered from the table; anything above pays for
    /// the [`global`](Self::global) Unicode property data.
    #[inline]
    pub fn char(c: char) -> (u8, GraphemeCategory) {
        // The Latin-1 test comes first so the common case is a table index and
        // nothing else — no lazy-init check, no vtable, no trie.
        let code = c as u32;
        if code <= LATIN1_MAX {
            return Self::LATIN1[code as usize];
        }
        Self::global().char_impl(c)
    }

    /// The width and class of one grapheme cluster.
    ///
    /// Single scalars — including two-byte Latin-1 — are answered from the
    /// table; a genuine multi-scalar cluster goes through
    /// `cluster_impl`.
    #[inline]
    pub fn str(s: &str) -> (u8, GraphemeCategory) {
        let bytes = s.as_bytes();

        match bytes {
            // A single ASCII byte is a whole cluster and by far the most common
            // input, so it short-circuits ahead of the lazy data too.
            [b] if b.is_ascii() => return Self::ascii(*b),
            [] => return (0, GraphemeCategory::Control),
            // `0xC2`/`0xC3` lead exactly `U+0080..=U+00FF`, and a two-byte
            // string holding one is a single Latin-1 scalar — table-answerable,
            // so `"é"` skips the Unicode data as surely as `'é'` does.
            [lead @ (0xC2 | 0xC3), tail] => {
                let code = ((u32::from(*lead) & 0x1F) << 6) | (u32::from(*tail) & 0x3F);
                return Self::LATIN1[code as usize];
            }
            _ => {}
        }

        Self::global().cluster_impl(s)
    }

    /// The Unicode `General_Category` of one scalar.
    pub fn general_category(c: char) -> GeneralCategory {
        Self::global().gc.get(c)
    }

    /// Width and class of one scalar above Latin-1.
    ///
    /// # Reading order
    ///
    /// One [`GeneralCategory`] lookup answers most of the question, and every
    /// later lookup is guarded by what it said. That ordering is the whole
    /// optimisation: the trie probes cost ~4.5ns each and this used to make
    /// five of them unconditionally.
    ///
    /// The guards are supersets of the properties they stand in front of, never
    /// substitutes for them, so a guard that is too generous only costs a lookup
    /// — it can never change an answer. `the_prefilters_never_hide_a_property`
    /// walks all of `U+0000..=U+10FFFF` to check each one still holds against the
    /// in-tree Unicode data, and `the_fast_paths_agree_with_the_slow_ones`
    /// re-derives every code point's answer the long way and compares.
    ///
    /// # Why `#[inline(never)]`
    ///
    /// Measured, like the `#[cold]` on `Arena::intern`. This body is the *slow*
    /// path — [`char`](Self::char) has already answered every Latin-1 scalar
    /// from a table by the time it is called — and it is big enough that
    /// inlining it pushes the table lookup out of the caller: `drawing/put_ascii`
    /// went 2.92ns → 3.11ns and `buffer/set_screen_ascii_120x40` 11.65µs →
    /// 12.25µs purely from this function growing. Keeping it out of line puts
    /// them at 2.57ns and 10.96µs, i.e. ahead of where they started. The ASCII
    /// path's cost is decided by what the *caller* can hold, so the guard is to
    /// keep this function's code out of it.
    #[inline(never)]
    fn char_impl(&self, c: char) -> (u8, GraphemeCategory) {
        let code = c as u32;
        if code <= LATIN1_MAX {
            return Self::LATIN1[code as usize];
        }

        let category = self.gc.get(c);
        match category {
            GeneralCategory::Control => return (0, GraphemeCategory::Control),
            // Cf: ZWSP, word joiner, bidi controls, ZWJ. Zero cells.
            GeneralCategory::Format => return (0, GraphemeCategory::Combining),
            // `Grapheme_Extend` is defined as `Me + Mn + Other_Grapheme_Extend`,
            // so every one of these is `GCB=Extend` and the trie below could
            // only agree with the category we already have.
            GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark => {
                return (0, GraphemeCategory::Combining);
            }
            // Above ASCII, `White_Space` is exactly `Zs ∪ Zl ∪ Zp`: the only
            // other white space up here is `U+0085`, which is `Cc` and already
            // returned. So the separate `White_Space` set — a fifth trie, once
            // consulted for every single character — is redundant with a
            // category we always look up anyway.
            //
            // NB this deliberately keeps the pre-existing answer for `U+3000`
            // IDEOGRAPHIC SPACE: whitespace at width 1, even though its East
            // Asian Width is Fullwidth. The old code reached the `White_Space`
            // test before the width test and returned the same thing. Width
            // policy is frozen into every minted handle, so changing it is a
            // format break, not a cleanup.
            GeneralCategory::SpaceSeparator
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator => return (1, GraphemeCategory::Whitespace),
            _ => {}
        }

        if may_compose(category, code) {
            match self.gcb.get(c) {
                // Grapheme_Extend: emoji modifiers, the spacing marks in
                // Other_Grapheme_Extend, the halfwidth voiced sound marks.
                GraphemeClusterBreak::Extend => return (0, GraphemeCategory::Combining),
                // Conjoining jamo compose onto a preceding L.
                GraphemeClusterBreak::V | GraphemeClusterBreak::T => {
                    return (0, GraphemeCategory::Combining);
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
        // so anything either one rules out is settled without a set probe —
        // which is what keeps the cost off Greek, Cyrillic, Arabic, Hebrew, Thai,
        // Devanagari and the wide CJK blocks, none of which contain an emoji but
        // all of which used to pay to prove it.
        let is_emoji = (wide || is_regional_indicator(c))
            && may_have_emoji_presentation(code)
            && self.ep.contains(c);
        let class = if is_emoji {
            GraphemeCategory::Emoji
        } else {
            GraphemeCategory::Text
        };

        (if wide { 2 } else { 1 }, class)
    }

    /// Width and class of a multi-scalar cluster.
    ///
    /// `#[inline(never)]`, like [`char_impl`](Self::char_impl) and for the same
    /// reason — see the note there.
    #[inline(never)]
    fn cluster_impl(&self, s: &str) -> (u8, GraphemeCategory) {
        const ZWJ: char = '\u{200D}';
        const VS16: char = '\u{FE0F}';
        const VS15: char = '\u{FE0E}';

        let mut chars = s.chars();
        // An empty cluster is a caller bug, not a combining mark.
        let Some(base) = chars.next() else {
            return (0, GraphemeCategory::Control);
        };

        let (w, class) = self.char_impl(base);
        if base.len_utf8() == s.len() {
            return (w, class);
        }

        // Two regional indicators are a flag; a lone one is a letter.
        let mut regional_indicator = is_regional_indicator(base);
        let mut vs15 = false;

        for c in chars {
            match c {
                // A ZWJ sequence or explicit emoji presentation renders as one
                // double-width glyph regardless of the base's width table.
                ZWJ | VS16 => return (2, GraphemeCategory::Emoji),
                VS15 => vs15 = true,
                _ if regional_indicator && is_regional_indicator(c) => {
                    return (2, GraphemeCategory::Emoji);
                }
                _ => regional_indicator = false,
            }
        }

        // VS15 only means something for a base that *defaults* to emoji
        // presentation; after a narrow text base it's a no-op, and it must not
        // narrow a genuinely wide CJK base.
        if vs15 && class == GraphemeCategory::Emoji {
            return (1, GraphemeCategory::Text);
        }
        (w, class)
    }
}

/// Can `code` still turn out to be `Extend`, `V` or `T` once its category has
/// failed to settle the question?
///
/// A prefilter in front of the `Grapheme_Cluster_Break` trie, and a superset of
/// the real answer: saying `true` too often costs one lookup, never a wrong
/// classification.
///
/// `Grapheme_Extend` is `Me + Mn + Other_Grapheme_Extend`, plus `Emoji_Modifier`
/// for the cluster-break property. [`char_impl`](GraphemeClassifier::char_impl)
/// has already returned for `Me`, `Mn`, `Cf` and the separators, which leaves
/// the emoji modifiers (`Sk`), the `Other_Grapheme_Extend` spacing marks (`Mc`),
/// the halfwidth voiced sound marks (`Lm`) — and the composing letters (`Lo`),
/// which are the conjoining jamo plus the Kirat Rai vowel signs.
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
        GeneralCategory::OtherLetter => is_composing_letter_block(code),
        _ => false,
    }
}

#[inline]
const fn is_composing_letter_block(code: u32) -> bool {
    let mut i = 0;
    while i < COMPOSING_LETTER_BLOCKS.len() {
        let (first, last) = COMPOSING_LETTER_BLOCKS[i];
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
    while i < EMOJI_RANGES.len() {
        let (first, last) = EMOJI_RANGES[i];
        if first <= code && code <= last {
            return true;
        }
        i += 1;
    }
    false
}

#[inline]
const fn is_regional_indicator(c: char) -> bool {
    let (first, last) = REGIONAL_INDICATORS;
    let code = c as u32;
    first <= code && code <= last
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Grapheme, Source};
    use icu_properties::props::WhiteSpace;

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
    fn reference(c: char) -> (u8, GraphemeCategory) {
        let ws = CodePointSetData::new::<WhiteSpace>();
        let this = GraphemeClassifier::global();

        if c.is_ascii() {
            return GraphemeClassifier::ascii(c as u8);
        }
        match this.gc.get(c) {
            GeneralCategory::Control => return (0, GraphemeCategory::Control),
            GeneralCategory::Format => return (0, GraphemeCategory::Combining),
            _ => {}
        }
        if ws.contains(c) {
            return (1, GraphemeCategory::Whitespace);
        }
        match this.gcb.get(c) {
            GraphemeClusterBreak::Extend => return (0, GraphemeCategory::Combining),
            GraphemeClusterBreak::V | GraphemeClusterBreak::T => {
                return (0, GraphemeCategory::Combining);
            }
            _ => {}
        }
        let w = match this.eaw.get(c) {
            EastAsianWidth::Wide | EastAsianWidth::Fullwidth => 2,
            _ => 1,
        };
        let class = if this.ep.contains(c) {
            GraphemeCategory::Emoji
        } else {
            GraphemeCategory::Text
        };
        (w, class)
    }

    /// The whole justification for the guards, checked against the whole code
    /// space rather than against a handful of examples.
    #[test]
    fn the_fast_paths_agree_with_the_slow_ones() {
        for c in all_chars() {
            assert_eq!(
                GraphemeClassifier::char(c),
                reference(c),
                "U+{:04X}",
                c as u32
            );
        }
    }

    /// Each guard states a containment about the Unicode data itself. Checking
    /// them separately means a future data update reports *which* assumption
    /// broke, rather than only that some code point now classifies differently.
    #[test]
    fn the_prefilters_never_hide_a_property() {
        let this = GraphemeClassifier::global();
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
                    may_compose(category, code),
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
                    ) || is_regional_indicator(c),
                    "an Emoji_Presentation char that is neither wide nor a \
                     regional indicator at U+{code:04X}"
                );
                assert!(
                    may_have_emoji_presentation(code),
                    "an Emoji_Presentation char outside EMOJI_RANGES at U+{code:04X}"
                );
            }

            // `Regional_Indicator` is a block, not an approximation of one — the
            // range test replaces the lookup rather than guarding it.
            assert_eq!(
                cluster_break == GraphemeClusterBreak::RegionalIndicator,
                is_regional_indicator(c),
                "Regional_Indicator at U+{code:04X}"
            );
        }
    }

    /// The Latin-1 half of the table is hand-written policy; this is what keeps
    /// it honest. (The ASCII half is pinned twice over — here and by
    /// `ascii_agrees_with_classify_char`.)
    #[test]
    fn the_latin1_table_agrees_with_the_unicode_tables() {
        for code in 0u32..=LATIN1_MAX {
            let c = char::from_u32(code).unwrap();
            assert_eq!(
                GraphemeClassifier::LATIN1[code as usize],
                reference(c),
                "U+{code:04X}"
            );
        }
    }

    /// `str` decodes a two-byte Latin-1 scalar itself rather than reaching for
    /// the Unicode data, so it has its own chance to disagree with `char`.
    #[test]
    fn the_two_byte_fast_path_agrees_with_char() {
        for code in 0x80u32..=LATIN1_MAX {
            let c = char::from_u32(code).unwrap();
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);

            assert_eq!(s.len(), 2);
            assert_eq!(
                GraphemeClassifier::str(s),
                GraphemeClassifier::char(c),
                "U+{code:04X}"
            );
        }
    }

    #[test]
    fn controls_beat_whitespace() {
        // '\n' is both `is_control` and `is_whitespace`; control wins.
        assert_eq!('\n'.classify(), (0, GraphemeCategory::Control));
        assert_eq!('\t'.classify(), (0, GraphemeCategory::Control));
        assert_eq!(' '.classify(), (1, GraphemeCategory::Whitespace));
    }

    #[test]
    fn widths() {
        assert_eq!('a'.classify(), (1, GraphemeCategory::Text));
        assert_eq!('中'.classify(), (2, GraphemeCategory::Text));
        assert_eq!('\u{0301}'.classify(), (0, GraphemeCategory::Combining));
    }

    /// Latin-1 is answered from the table; these are the entries that are not
    /// simply "one cell of text".
    #[test]
    fn latin1_has_more_than_letters_in_it() {
        assert_eq!('é'.classify(), (1, GraphemeCategory::Text));
        assert_eq!('\u{00A0}'.classify(), (1, GraphemeCategory::Whitespace)); // NBSP
        assert_eq!('\u{00AD}'.classify(), (0, GraphemeCategory::Combining)); // SHY
        assert_eq!('\u{0085}'.classify(), (0, GraphemeCategory::Control)); // NEL
        assert_eq!('\u{0080}'.classify(), (0, GraphemeCategory::Control)); // C1
    }

    #[test]
    fn a_single_scalar_cluster_matches_the_scalar() {
        // The invariant that keeps inline and interned handles equal.
        for c in ['a', ' ', '中', '🎉', '\u{0301}', '\n', '\t', '\u{85}', 'é'] {
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);
            assert_eq!(s.classify(), c.classify(), "{c:?}");
        }
    }

    #[test]
    fn zwj_and_vs16_are_wide_emoji() {
        assert_eq!(
            "👨\u{200D}👩\u{200D}👧".classify(),
            (2, GraphemeCategory::Emoji)
        );
        assert_eq!("☺\u{FE0F}".classify(), (2, GraphemeCategory::Emoji));
        assert_eq!("☺\u{FE0E}".classify(), (1, GraphemeCategory::Text));
        // A ZWJ after a text-presentation selector still wins: the answer is
        // fixed the moment either emoji marker is seen.
        assert_eq!(
            "☺\u{FE0E}\u{200D}☺".classify(),
            (2, GraphemeCategory::Emoji)
        );
    }

    #[test]
    fn a_pair_of_regional_indicators_is_a_flag() {
        assert_eq!("🇩🇪".classify(), (2, GraphemeCategory::Emoji));
        // A lone one is half a flag: `Emoji_Presentation`, but East Asian
        // Neutral, so it takes a single cell.
        assert_eq!('\u{1F1E9}'.classify(), (1, GraphemeCategory::Emoji));
    }

    #[test]
    fn combining_cluster_takes_the_base_width() {
        assert_eq!("e\u{0301}".classify(), (1, GraphemeCategory::Text));
        assert_eq!("中\u{0301}".classify(), (2, GraphemeCategory::Text));
    }

    #[test]
    fn an_empty_cluster_is_zero_width() {
        assert_eq!("".classify(), (0, GraphemeCategory::Control));
    }

    /// Conjoining jamo are `Lo`, like every CJK ideograph, and `may_compose`
    /// tells them apart by block. Getting that backwards would either make
    /// ideographs pay for a trie lookup (slow) or make jamo stop composing
    /// (wrong), so both directions are worth a named example.
    #[test]
    fn jamo_compose_and_ideographs_do_not() {
        assert_eq!('\u{1161}'.classify(), (0, GraphemeCategory::Combining)); // V
        assert_eq!('\u{11A8}'.classify(), (0, GraphemeCategory::Combining)); // T
        assert_eq!('\u{1100}'.classify(), (2, GraphemeCategory::Text)); // L, a real cell
        assert_eq!('中'.classify(), (2, GraphemeCategory::Text));
    }

    #[test]
    fn ascii_agrees_with_classify_char() {
        // `Grapheme::from_ascii` now reads this table directly, but it mints a
        // handle rather than a pair — this pins the tag bits back to the answer.
        for b in 0u8..=127 {
            let c = b as char;
            let g = Grapheme::from_ascii(b);
            assert_eq!((g.display_width(), g.category()), c.classify(), "{c:?}");
        }
    }

    #[test]
    fn bits_round_trip() {
        for class in [
            GraphemeCategory::Text,
            GraphemeCategory::Emoji,
            GraphemeCategory::Whitespace,
            GraphemeCategory::Control,
            GraphemeCategory::Continuation,
            GraphemeCategory::Combining,
        ] {
            assert_eq!(GraphemeCategory::from(class as u8), class);
        }
    }
}
