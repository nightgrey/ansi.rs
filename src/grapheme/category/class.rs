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
use utils::{bit};

/// Represents a gramephe's width and [`Category`].
#[bit(16)]
pub struct Class {
    /// The number of cells this glyph occupies on a terminal.
    ///
    /// This is the same as [`Grapheme::width`], but it is stored in the tag bits
    /// so it can be read without a table lookup.
    pub width: u8,
    /// The [`Category`] of this glyph.
    ///
    /// This is the same as [`Grapheme::category`], but it is stored in the tag
    /// bits so it can be read without a table lookup.
    #[bit::field(8)]
    pub category: Category,
}

impl From<Grapheme> for Class {
    fn from(grapheme: Grapheme) -> Self {
        Self::new(grapheme.width(), grapheme.category())
    }
}

