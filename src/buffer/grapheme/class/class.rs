//! The single authority on a glyph's display width and [`Category`].
//!
//! Every source shape — `char`, `str`, a handle, a cluster — routes its
//! classification through [`char`] or [`str`], so equal text always
//! classifies equally and the width/class policy lives in one place.
//!
//! # Reading order
//!
//! The classifier is written as a decision tree whose guards are *supersets* of
//! the properties they stand in front of, so a guard that is too generous costs
//! a lookup but can never change an answer. Two tests keep it honest against the
//! in-tree Unicode data: `the_fast_paths_agree_with_the_slow_ones` re-derives
//! every code point the long way and compares, and
//! `the_prefilters_never_hide_a_property` walks all of `U+0000..=U+10FFFF`
//! checking each containment assumption separately — so a data update reports
//! *which* assumption broke.
//!
//! # Cost
//!
//! Latin-1 is answered from a compile-time table and never touches the ICU
//! property data. Above that, one `General_Category` lookup settles most code
//! points; the remaining trie probes are guarded by what it said. `#[inline(never)]`
//! on the two slow paths is measured, not decorative — see the notes on
//! [`Properties::char`].
use super::super::{Category, Grapheme};
use super::classifier::*;
use crate::{Classification, Cluster};
use utils::bit;

/// Represents a gramephe's width and [`Category`].
#[bit(16)]
pub struct Class {
    /// The number of cells this glyph occupies on a terminal.
    ///
    /// This is the same as [`Grapheme::display_width`], but it is stored in the tag bits
    /// so it can be read without a table lookup.
    pub display_width: u8,
    /// The [`Category`] of this glyph.
    ///
    /// This is the same as [`Grapheme::category`], but it is stored in the tag
    /// bits so it can be read without a table lookup.
    #[bit::field(8)]
    pub category: Category,
}

impl Class {
    pub const EMPTY: Self = Class::new(0, Category::Whitespace);
}

const impl From<u8> for Class {
    fn from(value: u8) -> Self {
        debug_assert!(value.is_ascii());
        Classifier::LATIN1[value as usize]
    }
}

impl From<char> for Class {
    fn from(value: char) -> Self {
        // The Latin-1 test comes first so the common case is a table index and
        // nothing else — no lazy-init check, no vtable, no trie.
        let code = value as u32;
        if code <= Classifier::LATIN1_MAX {
            return Classifier::LATIN1[code as usize];
        }
        Classifier::new().char(value)
    }
}

impl From<&str> for Class {
    fn from(value: &str) -> Self {
        let bytes = value.as_bytes();

        match bytes {
            // A single ASCII byte is a whole cluster and by far the most common
            // input, so it short-circuits ahead of the lazy data too.
            [b] if b.is_ascii() => return Class::from(*b),
            [] => return Class::new(0, Category::Control),
            // `0xC2`/`0xC3` lead exactly `U+0080..=U+00FF`, and a two-byte string
            // holding one is a single Latin-1 scalar — table-answerable, so `"é"`
            // skips the Unicode data as surely as `'é'` does.
            [lead @ (0xC2 | 0xC3), tail] => {
                let code = ((u32::from(*lead) & 0x1F) << 6) | (u32::from(*tail) & 0x3F);
                return Classifier::LATIN1[code as usize];
            }
            _ => {}
        }

        Classifier::new().str(value)
    }
}

const impl From<Grapheme> for Class {
    fn from(value: Grapheme) -> Self {
        Self::new(value.display_width(), value.category())
    }
}
impl From<Cluster<'_>> for Class {
    fn from(value: Cluster) -> Self {
        Self::from(value.as_str())
    }
}
