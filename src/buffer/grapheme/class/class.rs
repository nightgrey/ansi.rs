use super::table;
use crate::{Category, Classification, Grapheme};

use utils_derive::bit;

const _: () = {
    assert!(Grapheme::CLASS_MASK == 0b111);
    assert!(Grapheme::WIDTH_MASK == 0b11);
    assert!(Grapheme::WIDTH_SHIFT == Grapheme::CLASS_SHIFT + 3);
};

#[bit(7, new = user)]
pub struct Class {
    /// The [`Category`] of this glyph.
    ///
    /// This is the same as [`Grapheme::category`], but it is stored in the tag
    /// bits so it can be read without a table lookup.
    #[bit::field(3)]
    category: Category,
    /// The number of cells this glyph occupies on a terminal.
    ///
    /// This is the same as [`Grapheme::display_width`], but it is stored in the tag bits
    /// so it can be read without a table lookup.
    #[bit::field(2)]
    width: u8,
    is_emoji_base: bool,
    is_pictographic: bool,
}

impl Class {
    /// What an empty cluster is: a caller bug, not a combining mark.
    pub(crate) const EMPTY: Self = Self::new(0, Category::Control);
    const WIDE_EMOJI: Self = Self::new(2, Category::Emoji);
    const NARROW_TEXT: Self = Self::new(1, Category::Text);

    pub const fn new(width: u8, category: Category) -> Self {
        Self::from_raw_parts(category, width, false, false)
    }

    /// Width and category already in [`Grapheme`] tag position (`| payload`).
    #[inline]
    pub(crate) const fn tag(self) -> u32 {
        ((self.0 & 0b0001_1111) as u32) << Grapheme::CLASS_SHIFT
    }

    #[cfg(test)]
    pub fn from_icu(value: char) -> Class {
        use icu_properties::props::{
            EastAsianWidth, EmojiModifier, EmojiPresentation, GeneralCategory,
            GraphemeClusterBreak, WhiteSpace,
        };
        use icu_properties::{CodePointMapData, CodePointSetData};

        let gc = CodePointMapData::<GeneralCategory>::new();
        let eaw = CodePointMapData::<EastAsianWidth>::new();
        let gcb = CodePointMapData::<GraphemeClusterBreak>::new();
        let ep = CodePointSetData::new::<EmojiPresentation>();
        let ws = CodePointSetData::new::<WhiteSpace>();
        let modifier = CodePointSetData::new::<EmojiModifier>();

        match gc.get(value) {
            GeneralCategory::Control => return Class::new(0, Category::Control),
            GeneralCategory::Format => return Class::new(0, Category::Combining),
            _ => {}
        }
        if ws.contains(value) {
            return Class::new(1, Category::Whitespace);
        }
        match gcb.get(value) {
            GraphemeClusterBreak::Extend | GraphemeClusterBreak::V | GraphemeClusterBreak::T => {
                return Class::new(0, Category::Combining);
            }
            _ => {}
        }
        let width = match eaw.get(value) {
            EastAsianWidth::Wide | EastAsianWidth::Fullwidth => 2,
            _ => 1,
        };

        match gc.get(value) {
            GeneralCategory::Control => return Class::new(0, Category::Control),
            GeneralCategory::Format => return Class::new(0, Category::Combining),
            _ => {}
        }
        if ws.contains(value) {
            return Class::new(width, Category::Whitespace); // was: 1
        }
        match gcb.get(value) {
            GraphemeClusterBreak::Extend if modifier.contains(value) => {} // falls through
            GraphemeClusterBreak::Extend | GraphemeClusterBreak::V | GraphemeClusterBreak::T => {
                return Class::new(0, Category::Combining);
            }
            _ => {}
        }
        Class::new(
            width,
            if ep.contains(value) {
                Category::Emoji
            } else {
                Category::Text
            },
        )
    }

    #[inline(never)]
    pub fn from_str_unchecked(s: &str) -> Class {
        const ZWJ: char = '\u{200D}';
        const VS16: char = '\u{FE0F}';
        const VS15: char = '\u{FE0E}';

        let mut chars = s.chars();
        let Some(base) = chars.next() else {
            return Class::EMPTY;
        };

        let base_class = Class::from(base);
        let mut vs15 = false;

        for c in chars {
            match c {
                // A joiner only builds an emoji sequence on a pictographic base;
                // after `a` or a virama it is just a joiner and changes nothing.
                ZWJ if base_class.is_pictographic() => return Class::WIDE_EMOJI,
                VS16 if base_class.is_emoji_base() => return Class::WIDE_EMOJI,
                VS15 => vs15 = true,
                // Two regional indicators are a flag; a lone one is half of one.
                _ if matches!(base, '\u{1F1E6}'..='\u{1F1FF}')
                    && matches!(c, '\u{1F1E6}'..='\u{1F1FF}') =>
                {
                    return Class::WIDE_EMOJI;
                }
                _ => {}
            }
        }

        // VS15 only means something for a base that *defaults* to emoji
        // presentation; it must not narrow a genuinely wide CJK base.
        if vs15 && base_class.category() == Category::Emoji {
            Class::NARROW_TEXT
        } else {
            base_class
        }
    }
}
const impl From<Grapheme> for Class {
    #[inline]
    fn from(value: Grapheme) -> Self {
        Class::new(value.display_width(), value.category())
    }
}
const impl From<Class> for Grapheme {
    #[inline]
    fn from(value: Class) -> Self {
        Grapheme::from_bits((value.into_bits() as u32) << Grapheme::CLASS_SHIFT)
    }
}
const impl From<u8> for Class {
    #[inline]
    fn from(value: u8) -> Self {
        Self(table::LATIN1[value as usize])
    }
}
const impl From<char> for Class {
    #[inline]
    fn from(value: char) -> Self {
        let code = value as u32;
        if code < 0x100 {
            return Class::from(code as u8);
        }
        // `char` guarantees `code <= 0x10FFFF`; the generator emits exactly
        // `0x110000 >> SHIFT` first-stage entries, and every first-stage entry is a
        // valid block id. Both are pinned by the exhaustive test below. If bounds
        // checks show up in a profile, `get_unchecked` is justified by that test.
        let block = table::STAGE1[(code >> table::SHIFT) as usize] as usize;
        Class(table::STAGE2[(block << table::SHIFT) | (code as usize & ((1 << table::SHIFT) - 1))])
    }
}

impl From<&str> for Class {
    #[inline]
    fn from(value: &str) -> Self {
        match value.as_bytes() {
            [] => Class::EMPTY,
            [b] if b.is_ascii() => Class::from(*b),
            // 0xC2/0xC3 lead exactly U+0080..=U+00FF. A valid two-byte string with
            // one of them is a single Latin-1 scalar. (u8 math cannot overflow:
            // (3 << 6) | 0x3F == 0xFF.)
            &[lead @ (0xC2 | 0xC3), tail] => Class::from(((lead & 0x1F) << 6) | (tail & 0x3F)),
            _ => Class::from_str_unchecked(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Classification;
    use icu_properties::CodePointSetData;
    use icu_properties::props::{Emoji, EmojiModifier, ExtendedPictographic};

    fn chars() -> impl Iterator<Item = char> {
        (0u32..=0x0010_FFFF).filter_map(char::from_u32)
    }

    #[test]
    fn the_table_agrees_with_the_reference_everywhere() {
        for c in chars() {
            assert_eq!(Class::from(c), Class::from_icu(c), "U+{:04X}", c as u32);
        }
    }

    #[test]
    fn the_flags_agree_with_the_properties() {
        let emoji = CodePointSetData::new::<Emoji>();
        let pict = CodePointSetData::new::<ExtendedPictographic>();
        for c in chars() {
            let p = Class::from(c);
            assert_eq!(
                p.is_emoji_base(),
                emoji.contains(c),
                "Emoji U+{:04X}",
                c as u32
            );
            assert_eq!(
                p.is_pictographic(),
                pict.contains(c),
                "ExtPict U+{:04X}",
                c as u32
            );
        }
    }

    /// The invariant that keeps scalar and interned handles equal, for every
    /// scalar rather than a sample.
    #[test]
    fn a_single_scalar_cluster_matches_the_scalar() {
        let mut buf = [0u8; 4];
        for c in chars() {
            let s = &*c.encode_utf8(&mut buf);
            assert_eq!(Class::from(s), Class::from(c), "U+{:04X}", c as u32);
        }
    }

    #[test]
    fn controls_beat_whitespace() {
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

    #[test]
    fn latin1_has_more_than_letters_in_it() {
        assert_eq!(Class::from('é'), Class::new(1, Category::Text));
        assert_eq!(Class::from('\u{00A0}'), Class::new(1, Category::Whitespace));
        assert_eq!(Class::from('\u{00AD}'), Class::new(0, Category::Combining));
        assert_eq!(Class::from('\u{0085}'), Class::new(0, Category::Control));
        assert_eq!(Class::from('\u{0080}'), Class::new(0, Category::Control));
    }

    #[test]
    fn zwj_and_vs16_are_wide_emoji() {
        assert_eq!(
            Class::from("👨\u{200D}👩\u{200D}👧"),
            Class::new(2, Category::Emoji)
        );
        assert_eq!(Class::from("☺\u{FE0F}"), Class::new(2, Category::Emoji));
        assert_eq!(Class::from("☺\u{FE0E}"), Class::new(1, Category::Text));
        assert_eq!(
            Class::from("☺\u{FE0E}\u{200D}☺"),
            Class::new(2, Category::Emoji)
        );
        // keycap
        assert_eq!(
            Class::from("1\u{FE0F}\u{20E3}"),
            Class::new(2, Category::Emoji)
        );
    }

    /// Joiners and selectors on a base that is not an emoji do not widen it.
    #[test]
    fn markers_on_non_emoji_bases_do_nothing() {
        assert_eq!(Class::from("a\u{200D}"), Class::new(1, Category::Text));
        assert_eq!(Class::from("a\u{FE0F}"), Class::new(1, Category::Text));
        // Devanagari KA + VIRAMA + ZWJ
        assert_eq!(
            Class::from("\u{0915}\u{094D}\u{200D}"),
            Class::new(1, Category::Text)
        );
    }

    #[test]
    fn a_pair_of_regional_indicators_is_a_flag() {
        assert_eq!(Class::from("🇩🇪"), Class::new(2, Category::Emoji));
        assert_eq!(Class::from('\u{1F1E9}'), Class::new(1, Category::Emoji));
    }

    #[test]
    fn combining_cluster_takes_the_base_width() {
        assert_eq!(Class::from("e\u{0301}"), Class::new(1, Category::Text));
        assert_eq!(Class::from("中\u{0301}"), Class::new(2, Category::Text));
        assert_eq!(Class::from("👍\u{1F3FD}"), Class::new(2, Category::Emoji));
    }

    #[test]
    fn an_empty_cluster_is_zero_width() {
        assert_eq!(Class::from(""), Class::new(0, Category::Control));
    }

    #[test]
    fn jamo_compose_and_ideographs_do_not() {
        assert_eq!(Class::from('\u{1161}'), Class::new(0, Category::Combining)); // V
        assert_eq!(Class::from('\u{11A8}'), Class::new(0, Category::Combining)); // T
        assert_eq!(Class::from('\u{1100}'), Class::new(2, Category::Text)); // L
        assert_eq!(Class::from('中'), Class::new(2, Category::Text));
    }

    #[test]
    fn ascii_agrees_with_grapheme_from_u8() {
        for b in 0u8..=127 {
            let g = Grapheme::from(b);
            assert_eq!(
                Class::new(g.display_width(), g.category()),
                Class::from(b as char),
                "{:?}",
                b as char
            );
        }
    }

    #[test]
    fn tag_bits_match_the_grapheme_layout() {
        for c in ['a', '中', '🎉', '\u{0301}', ' '] {
            let tag = c.class().tag();
            assert_eq!(
                ((tag >> Grapheme::WIDTH_SHIFT) & Grapheme::WIDTH_MASK) as u8,
                c.display_width()
            );
            assert_eq!(
                Category::from_bits(((tag >> Grapheme::CLASS_SHIFT) & Grapheme::CLASS_MASK) as u8),
                c.category()
            );
        }
    }

    #[test]
    fn a_lone_emoji_modifier_is_a_wide_swatch() {
        assert_eq!(Class::from('\u{1F3FD}'), Class::new(2, Category::Emoji));
        // ...but after a base it is part of the cluster.
        assert_eq!(Class::from("👍\u{1F3FD}"), Class::new(2, Category::Emoji));
    }

    #[test]
    fn ideographic_space_is_two_cells_of_whitespace() {
        assert_eq!(Class::from('\u{3000}'), Class::new(2, Category::Whitespace));
    }

    /// Which wide code points does the zero-width `Extend` rule still swallow?
    /// Run once with `cargo test wide_extends -- --nocapture`, then pin the list.
    #[test]
    fn wide_extends_that_are_not_emoji_modifiers() {
        use icu_properties::props::{
            EastAsianWidth, EmojiModifier, GeneralCategory, GraphemeClusterBreak,
        };
        use icu_properties::{CodePointMapData, CodePointSetData};

        let gc = CodePointMapData::<GeneralCategory>::new();
        let eaw = CodePointMapData::<EastAsianWidth>::new();
        let gcb = CodePointMapData::<GraphemeClusterBreak>::new();
        let modifier = CodePointSetData::new::<EmojiModifier>();

        let found: Vec<u32> = chars()
            .filter(|&c| {
                !matches!(
                    gc.get(c),
                    GeneralCategory::Control
                        | GeneralCategory::Format
                        | GeneralCategory::NonspacingMark
                        | GeneralCategory::EnclosingMark
                        | GeneralCategory::SpaceSeparator
                        | GeneralCategory::LineSeparator
                        | GeneralCategory::ParagraphSeparator
                ) && gcb.get(c) == GraphemeClusterBreak::Extend
                    && matches!(eaw.get(c), EastAsianWidth::Wide | EastAsianWidth::Fullwidth)
                    && !modifier.contains(c)
            })
            .map(|c| c as u32)
            .collect();

        for c in &found {
            println!("U+{c:04X} {:?}", gc.get(char::from_u32(*c).unwrap()));
        }
        // My guess; replace with whatever the run prints.
        assert_eq!(found, [0x302E, 0x302F]);
    }
}
