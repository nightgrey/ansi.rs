//! [`Graphemes`] — sources in, handles out, with the arena riding along.
//!
//! This is the only place a run of text becomes a run of [`Grapheme`]s, and it can
//! carry its own [`GraphemeContextMut`] context. That is what lets every consumer take
//! *sources* and no separate `&mut Arena` parameter:
//!
//! ```
//! # use kosmos::{Arena, Buffer, IntoSources};
//! let mut buffer = Buffer::new(20, 2);
//! let mut arena = Arena::new();
//!
//! // No arena: single scalars mint in place, a cluster would be REPLACEMENT.
//! buffer.text(0usize, "hello", None);
//! // With one: clusters intern and render.
//! buffer.text(1usize, "héllo 👨\u{200D}👩".graphemes().with(&mut arena), None);
//! ```
//!
//! A `Glyphs` is itself an `Iterator<Item = Glyph>` and a [`Grapheme`] is a
//! [`Source`], so it satisfies [`IntoSources`] by returning itself — the context
//! rides along with it, and re-wrapping one costs nothing (a handle passes
//! through minting unchanged).
//!
//! # What the iterator does to its input
//!
//! - **Controls are dropped.** A control character can never occupy a cell, so every sink would
//!   have to skip it; doing it here is the cheap order, because the glyph's class tag is already in
//!   hand. [`grapheme_sources()`](Graphemes::grapheme_sources) is the faithful view.
//! - **Errors become [`Grapheme::REPLACEMENT`]**, which keeps a row's columns aligned.
//!   [`fallible`](Graphemes::fallible) surfaces them instead.

use crate::{
    Grapheme, GraphemeContext, GraphemeContextMut, GraphemeError, IntoSources, Null, Source,
};
use derive_more::{Deref, DerefMut};
use std::iter::FusedIterator;
use std::marker::Destruct;

/// [`Graphemes`] with the errors surfaced instead of substituted.
///
/// Reached through [`Graphemes::fallible`] or
/// [`Sources::try_glyphs`](crate::IntoSources::try_graphemes).
#[derive(Debug, Clone)]
#[repr(transparent)]
pub struct Graphemes<I, C = Null>(TryGraphemes<I, C>);
impl<I> Graphemes<I, Null> {
    pub fn new(iter: impl IntoSources<IntoSources = I>) -> Graphemes<I, Null> {
        Graphemes(TryGraphemes::new(iter))
    }
}

impl<I, C> Graphemes<I, C> {
    /// Assemble from an iterator and a context.
    #[inline]
    pub(crate) const fn from_raw_parts(iter: I, ctx: C) -> Self {
        Graphemes(TryGraphemes::from_raw_parts(iter, ctx))
    }

    #[inline]
    pub fn with<C2: GraphemeContextMut>(self, ctx: C2) -> Graphemes<I, C2> {
        Graphemes(self.0.with(ctx))
    }

    pub fn strict(self) -> TryGraphemes<I, C> {
        self.0
    }
}

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Iterator for Graphemes<I, C> {
    type Item = Grapheme;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        // A control character never occupies a cell, so the lossy view drops
        // it here — every sink would otherwise have to skip it. The strict
        // [`TryGraphemes`] keeps them.
        loop {
            let grapheme = self.0.ctx.insert(self.0.iter.next()?);
            if !grapheme.is_control() {
                return Some(grapheme);
            }
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        // Dropping controls makes the lower bound worthless, but the upper one
        // still bounds the allocation correctly.
        let (_, upper) = self.0.iter.size_hint();
        (0, upper)
    }
}
impl<I: FusedIterator<Item: Source>, C: GraphemeContextMut> FusedIterator for Graphemes<I, C> {}
impl<I: ExactSizeIterator<Item: Source>, C: GraphemeContextMut> ExactSizeIterator
    for Graphemes<I, C>
{
}
impl<I: Iterator<Item: Source>, C: GraphemeContextMut> IntoSources for Graphemes<I, C> {
    type IntoSources = Self;

    fn sources(self) -> Self::IntoSources {
        self
    }
}
/// [`Graphemes`] with the errors surfaced instead of substituted.
///
/// Reached through [`Graphemes::fallible`] or
/// [`Sources::try_glyphs`](crate::IntoSources::try_graphemes).
#[derive(Debug, Clone)]
pub struct TryGraphemes<I, C = Null> {
    pub(crate) iter: I,
    pub(crate) ctx: C,
}
impl<I> TryGraphemes<I, Null> {
    pub fn new(iter: impl IntoSources<IntoSources = I>) -> TryGraphemes<I, Null> {
        TryGraphemes {
            iter: iter.sources(),
            ctx: Null,
        }
    }
}

impl<I, C> TryGraphemes<I, C> {
    /// Assemble from an iterator and a context.
    #[inline]
    pub(crate) const fn from_raw_parts(iter: I, ctx: C) -> Self {
        Self { iter, ctx }
    }

    #[inline]
    pub fn with<C2: GraphemeContextMut>(self, ctx: C2) -> TryGraphemes<I, C2> {
        TryGraphemes {
            iter: self.iter,
            ctx,
        }
    }

    pub fn lossy(self) -> Graphemes<I, C> {
        Graphemes(self)
    }
}

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Iterator for TryGraphemes<I, C> {
    type Item = Result<Grapheme, GraphemeError>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.ctx.try_insert(self.iter.next()?))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}
impl<I: FusedIterator<Item: Source>, C: GraphemeContextMut> FusedIterator for TryGraphemes<I, C> {}
impl<I: ExactSizeIterator<Item: Source>, C: GraphemeContextMut> ExactSizeIterator
    for TryGraphemes<I, C>
{
}
impl<I: Iterator<Item: Source>, C: GraphemeContextMut> IntoSources for TryGraphemes<I, C> {
    type IntoSources = Self;

    fn sources(self) -> Self::IntoSources {
        self
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, IntoSources};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn controls_never_become_cells() {
        assert_eq!("a\x1bb".graphemes().count(), 2);
        assert_eq!("a\nb".graphemes().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".sources().count(), 3);
        // ...and the faithful view (controls intact) is reachable after the fact.
        assert_eq!("a\x1bb".graphemes().strict().count(), 3);
    }

    #[test]
    fn without_a_context_a_cluster_is_replaced() {
        let glyphs: Vec<_> = FAMILY.graphemes().collect();
        assert_eq!(glyphs, [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn with_a_context_a_cluster_interns() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY.graphemes().with(&mut arena).collect();

        assert_eq!(glyphs.len(), 1);
        assert!(glyphs[0].is_extended());
        assert_eq!(arena.get(glyphs[0]).unwrap(), FAMILY);
    }

    #[test]
    fn the_fallible_tier_reports_what_the_lossy_one_substitutes() {
        let results: Vec<_> = FAMILY.graphemes().strict().collect();
        assert!(matches!(
            results.as_slice(),
            [Err(GraphemeError::RequiresContext)]
        ));

        let mut arena = Arena::new();
        let results: Vec<_> = FAMILY.graphemes().strict().with(&mut arena).collect();
        assert!(matches!(results.as_slice(), [Ok(g)] if g.is_extended()));
    }

    /// A `Glyphs` is an ordinary iterator of handles, so it goes back in
    /// wherever sources go — and a handle passes through minting unchanged.
    #[test]
    fn handles_round_trip_through_the_pipeline() {
        let mut arena = Arena::new();
        let once: Vec<_> = FAMILY.graphemes().with(&mut arena).collect();
        let twice: Vec<_> = once.clone().graphemes().collect();

        assert_eq!(once, twice);
        assert_eq!(arena.len(), 1, "a round trip must not re-intern");
    }

    #[test]
    fn a_context_can_be_attached_late() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY.graphemes().with(&mut arena).collect();
        assert!(glyphs[0].is_extended());
    }

    #[test]
    fn lossy_restores_the_substituting_view() {
        let results = FAMILY.graphemes().strict().lossy();
        assert_eq!(results.collect::<Vec<_>>(), [Grapheme::REPLACEMENT]);
    }

    /// Dropping controls means the lower bound is worthless, but the upper one
    /// still preallocates correctly.
    #[test]
    fn size_hint_bounds_the_output() {
        assert_eq!("abc".graphemes().size_hint(), (0, Some(3)));
        assert_eq!("a\x1bb".graphemes().collect::<Vec<_>>().len(), 2);
    }
}
