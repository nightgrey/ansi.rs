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
use crate::{Cluster, GraphemeError};
use utils::bit;

pub const trait Classifiable {
    fn class(&self) -> Class;
    /// Display width in cells, `0..=2`.
    ///
    /// This is the number of columns the terminal advances. A zero-width grapheme
    /// still occupies a cell — see [`cells`](Self::column_width).
    fn display_width(&self) -> u8;

    /// Columns this grapheme claims in the grid — [`width`](Self::display_width), but at
    /// least 1.
    ///
    /// Zero-width graphemes still sit in a cell, so this is what the buffer and the
    /// paint surfaces advance by.
    fn column_width(&self) -> u8 {
        self.display_width().max(1)
    }
    /// The [`Category`].
    fn category(&self) -> Category;

    /// `true` when this is the trailing cell of a width-2 grapheme.
    #[inline]
    #[must_use]
    fn is_continuation(&self) -> bool {
        self.category().is_continuation()
    }

    /// `true` when the grapheme is whitespace.
    #[inline]
    #[must_use]
    fn is_whitespace(&self) -> bool {
        self.category().is_whitespace()
    }

    /// `true` when the grapheme is a control character.
    #[inline]
    #[must_use]
    fn is_control(&self) -> bool {
        self.category().is_control()
    }

    /// `true` when the grapheme is blank.
    #[inline]
    #[must_use]
    fn is_blank(&self) -> bool {
        self.category().is_blank()
    }
}

const impl Classifiable for u8 {
    fn class(&self) -> Class {
        Class::from(*self)
    }
    fn display_width(&self) -> u8 {
        debug_assert!(self.is_ascii());
        Classifier::LATIN1[*self as usize].display_width()
    }
    fn category(&self) -> Category {
        Category::from(*self)
    }
}

impl Classifiable for char {
    fn class(&self) -> Class {
        Class::from(*self)
    }

    fn display_width(&self) -> u8 {
        Classifier::new().char_width(*self)
    }

    fn category(&self) -> Category {
        Category::from(*self)
    }
}

impl Classifiable for str {
    fn class(&self) -> Class {
        Class::from(self)
    }

    fn display_width(&self) -> u8 {
        Classifier::new().str_width(self)
    }

    fn category(&self) -> Category {
        Category::from(self)
    }
}

const impl Classifiable for Grapheme {
    fn class(&self) -> Class {
        Class::from(*self)
    }

    fn display_width(&self) -> u8 {
        ((self.into_inner() >> Self::WIDTH_SHIFT) & Self::WIDTH_MASK) as u8
    }

    fn column_width(&self) -> u8 {
        if self.display_width() == 0 {
            1
        } else {
            self.display_width()
        }
    }

    fn category(&self) -> Category {
        Category::from(*self)
    }
}

const impl Classifiable for Option<Grapheme> {
    fn class(&self) -> Class {
        self.as_ref()
            .map(Classifiable::class)
            .unwrap_or(Class::EMPTY)
    }
    fn display_width(&self) -> u8 {
        self.as_ref().map(Classifiable::display_width).unwrap_or(0)
    }
    fn category(&self) -> Category {
        self.as_ref()
            .map(Classifiable::category)
            .unwrap_or(Category::Whitespace)
    }
}

const impl Classifiable for Result<Grapheme, GraphemeError> {
    fn class(&self) -> Class {
        self.as_ref()
            .map(Classifiable::class)
            .unwrap_or(Class::EMPTY)
    }
    fn display_width(&self) -> u8 {
        self.as_ref().map(Classifiable::display_width).unwrap_or(0)
    }
    fn category(&self) -> Category {
        self.as_ref()
            .map(Classifiable::category)
            .unwrap_or(Category::Whitespace)
    }
}

const impl<C: [const] Classifiable + ?Sized> Classifiable for &C {
    fn class(&self) -> Class {
        Classifiable::class(*self)
    }

    fn display_width(&self) -> u8 {
        Classifiable::display_width(*self)
    }

    fn category(&self) -> Category {
        Classifiable::category(*self)
    }
}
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

    #[inline]
    pub fn column_width(&self) -> u8 {
        self.display_width().max(1)
    }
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
