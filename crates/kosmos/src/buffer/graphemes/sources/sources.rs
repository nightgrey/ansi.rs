//! [`IntoSources`] — the "this is a run of sources" input seam.
//!
//! Everything that can be encoded as graphemes arrives through here: text,
//! containers of [`IntoSource`] items, arbitrary iterators, and a single source
//! on its own. The trait's job is to hand back an iterator; turning that
//! iterator into handles is [`Graphemes`]'s job, and
//! [`into_graphemes`](IntoSources::encode) is the bridge.
//!
//! # The `Via` parameter
//!
//! `IntoSources<Via>` carries an inference marker that callers never name and
//! never write. It exists because the three input families cannot be covered by
//! one impl and *do* need to coexist:
//!
//! ```text
//! ViaIterator   every IntoIterator whose items are IntoSource
//! ViaText       &str, &String — segmented into clusters
//! ViaSource     char, u8, Grapheme, Cluster, Source — exactly one
//! ```
//!
//! A blanket `impl<I: IntoIterator<Item: IntoSource>> IntoSources for I`
//! conflicts with `impl IntoSources for &str`, and not for a reason we can
//! design around: rustc refuses it because *upstream* could add
//! `IntoIterator for &str` in a future release (E0119). Distinct `Via` types
//! make the impls disjoint by construction, and since each input type belongs to
//! exactly one family, inference always has a single candidate.
//!
//! The cost is one extra type parameter on functions that accept sources:
//!
//! ```
//! # use kosmos::{IntoSources, Style};
//! fn write<S: IntoSources<K>, K>(sources: S) -> usize {
//!     sources.encode().count()
//! }
//!
//! assert_eq!(write("héllo"), 5);          // ViaText
//! assert_eq!(write(vec!['a', 'b']), 2);   // ViaIterator
//! assert_eq!(write('中'), 1);             // ViaSource
//! ```


use super::{Graphemes, TryGraphemes};
use crate::{Segmentation, IntoSource};
use std::borrow::Cow;
use std::iter;
use unicode_segmentation::UnicodeSegmentation;

/// Zero or more [`Source`](crate::Source)s.
///
/// See the [module docs](self) for what `Via` is and why it is there.
pub trait IntoSources<Via = ViaIterator> {
    /// The iterator this source family produces. Its items are only required to
    /// be [`IntoSource`]; conversion happens per item, inside the loop, so an
    /// owned container can yield owned items without anything dangling.
    type Iter: Iterator<Item: IntoSource>;

    /// Every source, verbatim — controls included, nothing encoded.
    ///
    /// # Why not `iter`
    ///
    /// This takes `self` **by value**, while every container it is implemented
    /// for has an inherent `iter` taking `&self`. For a receiver like
    /// `&Vec<S>` the by-value trait method is the *better* match, so an `iter`
    /// here would resolve back to itself — `&Vec<S>`, `&SmallVec<S, N>` and
    /// `&Cow<[S]>` each recursed until the stack died. Nothing shadows
    /// `into_sources`.
    fn into_sources(self) -> Self::Iter;

    /// A [`Grapheme`](crate::Grapheme) per source.
    ///
    /// If the source does not bring an arena, graphemes that would need one are
    /// substituted with [`Grapheme::REPLACEMENT`](crate::Grapheme::REPLACEMENT).
    ///
    /// Add an arena with [`Graphemes::with_context`] and neither happens:
    ///
    /// ```
    /// # use kosmos::{Arena, IntoSources};
    /// let mut arena = Arena::new();
    /// let handles: Vec<_> = "e\u{0301}!".encode().with_context(&mut arena).collect();
    ///
    /// assert!(handles[0].is_extended());
    /// assert_eq!(handles.len(), 2);
    /// ```
    #[inline]
    fn encode(self) -> Graphemes<Self::Iter>
    where
        Self: Sized,
    {
        Graphemes::inline(self.into_sources())
    }


    /// A [`Grapheme`](crate::Grapheme) per source.
    ///
    /// If the source does not bring an arena, an error is returned.
    ///
    /// ```
    /// # use kosmos::{Arena, IntoSources};
    /// let mut arena = Arena::new();
    /// let handles: Vec<_> = "e\u{0301}!".try_encode().collect();
    ///
    /// assert!(handles[0].is_ok());
    /// assert_eq!(handles.len(), 2);
    /// ```
    fn try_encode(self) -> TryGraphemes<Self::Iter>
    where
        Self: Sized,
    {
        TryGraphemes::inline(self.into_sources())
    }
}

/// Inference marker: the source is an [`IntoIterator`] of [`IntoSource`] items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ViaIterator;

/// Inference marker: the source is text, to be segmented into clusters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ViaText;

/// Inference marker: the source is exactly one grapheme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ViaSource;


/// Any iterable of sources — `Vec<char>`, `&[Grapheme]`, `[&str; N]`,
/// `Option<char>`, `text.chars().rev()`, and [`Graphemes`] itself.
impl<I: IntoIterator<Item: IntoSource>> IntoSources<ViaIterator> for I {
    type Iter = I::IntoIter;

    #[inline]
    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}

impl<'a> IntoSources<ViaText> for &'a str {
    type Iter = Segmentation<'a>;

    #[inline]
    fn into_sources(self) -> Self::Iter {
        Segmentation::new(self)
    }
}

impl<'a> IntoSources<ViaText> for &'a String {
    type Iter = Segmentation<'a>;

    #[inline]
    fn into_sources(self) -> Self::Iter {
        Segmentation::new(self)
    }
}

impl<'a> IntoSources<ViaText> for &'a Cow<'a, str> {
    type Iter = Segmentation<'a>;

    #[inline]
    fn into_sources(self) -> Self::Iter {
        Segmentation::new(self)
    }
}

/// A single source is a run of one — so `put`-shaped values work anywhere a run
/// is accepted, without a `[g]` wrapper at the call site.
macro_rules! sources_for_one {
    ($($ty:ty),* $(,)?) => {$(
        impl<'a> IntoSources<ViaSource> for $ty {
            type Iter = iter::Once<Self>;

            #[inline]
            fn into_sources(self) -> Self::Iter {
                iter::once(self)
            }
        }
    )*};
}

sources_for_one!(
    char,
    u8,
    crate::Grapheme,
    crate::Cluster<'a>,
    crate::Source<'a>
);

#[test]
fn test() {
    use super::super::*;
    let mut arena = Arena::new();

    let handles = "abc".encode().with_context(&mut arena);

    let en = handles;

}