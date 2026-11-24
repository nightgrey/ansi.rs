//! [`Graphemes`] — sources in, handles out, with the arena riding along.
//!
//! This is the only place a run of text becomes a run of [`Grapheme`]s, and it can
//! carry its own [`GraphemeContextMut`] context. That is what lets every consumer take
//! *sources* and no separate `&mut Arena` parameter:
//!
//! ```
//! # use kosmos::{Arena, Buffer, GraphemeSources};
//! let mut buffer = Buffer::new(20, 2);
//! let mut arena = Arena::new();
//!
//! // No arena: single scalars mint in place, a cluster would be REPLACEMENT.
//! buffer.text(0, "hello", None);
//! // With one: clusters intern and render.
//! buffer.text(1, "héllo 👨\u{200D}👩".graphemes_with(&mut arena), None);
//! ```
//!
//! A `Glyphs` is itself an `Iterator<Item = Glyph>` and a [`Grapheme`] is a
//! [`GraphemeSource`], so it satisfies [`GraphemeSources`] by returning itself — the context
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
    Grapheme, GraphemeContext, GraphemeContextMut, GraphemeError, GraphemeSource, GraphemeSources,
    Null,
};
use std::iter::FusedIterator;
use std::marker::Destruct;

/// A glyph per source, with controls dropped and a context to intern into.
///
/// Errors become [`Grapheme::REPLACEMENT`] — see the module docs. Use
/// [`fallible`](Self::fallible) to see them instead.
///
/// Build one through [`Sources::glyphs`](crate::GraphemeSources::graphemes) or
/// [`Sources::graphemes_with()`](crate::GraphemeSources::graphemes_with).
#[derive(Debug, Clone, Copy)]
pub struct Graphemes<I, C = Null> {
    pub(crate) iter: I,
    pub(crate) ctx: C,
}
impl<I, C> Graphemes<I, C> {
    /// Assemble from an iterator and a context.
    #[inline]
    pub(crate) fn from_raw_parts(iter: I, ctx: C) -> Self {
        Self { iter, ctx }
    }

    #[inline]
    pub fn with<C2: GraphemeContextMut>(self, ctx: C2) -> Graphemes<I, C2> {
        Graphemes {
            iter: self.iter,
            ctx,
        }
    }

    /// Surface minting errors instead of substituting
    /// [`Grapheme::REPLACEMENT`].
    #[inline]
    pub const fn fallible(self) -> TryGraphemes<I, C> {
        TryGraphemes(self)
    }
}

impl<I> Graphemes<I, Null> {
    pub fn new(graphemes: impl GraphemeSources<IntoIter = I>) -> Graphemes<I> {
        Graphemes {
            iter: graphemes.grapheme_sources(),
            ctx: Null,
        }
    }
}

impl<I: Iterator<Item: GraphemeSource>, C: GraphemeContextMut> Graphemes<I, C> {
    /// The next mintable source's glyph — controls skipped, errors intact.
    ///
    /// The one place the loop lives; both iterators are this plus an error
    /// policy.
    ///
    /// Controls are dropped **after** minting, by testing the glyph's class tag.
    /// That looks like the wasteful order and is the cheap one: minting
    /// classifies anyway, so the tag bit is already paid for, while asking the
    /// *source* would classify the cluster a second time — i.e. the whole
    /// per-frame text cost, doubled. (The source-level test is still the right
    /// one for [`Sources::grapheme_sources()`](crate::GraphemeSources::grapheme_sources), which
    /// mints nothing.)
    #[inline]
    fn next_impl(&mut self) -> Option<Result<Grapheme, GraphemeError>> {
        loop {
            let item = self.iter.next()?;
            let minted = self.ctx.try_insert(item);

            if matches!(minted, Ok(glyph) if glyph.is_control()) {
                continue;
            }

            return Some(minted);
        }
    }
}

impl<I: Iterator<Item: GraphemeSource>, C: GraphemeContextMut> Iterator for Graphemes<I, C> {
    type Item = Grapheme;

    #[inline]
    fn next(&mut self) -> Option<Grapheme> {
        self.next_impl()
            .map(|minted| minted.unwrap_or(Grapheme::REPLACEMENT))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        // Controls are dropped, so only the upper bound survives.
        (0, self.iter.size_hint().1)
    }
}

impl<I: FusedIterator<Item: GraphemeSource>, C: GraphemeContextMut> FusedIterator
    for Graphemes<I, C>
{
}

/// [`Graphemes`] with the errors surfaced instead of substituted.
///
/// Reached through [`Graphemes::fallible`] or
/// [`Sources::try_glyphs`](crate::GraphemeSources::try_graphemes).
#[derive(Debug, Clone, Copy)]
pub struct TryGraphemes<I, C = Null>(pub(crate) Graphemes<I, C>);

impl<I, C> TryGraphemes<I, C> {
    /// Assemble from an iterator and a context.
    #[inline]
    pub(crate) fn from_raw_parts(iter: I, ctx: C) -> Self {
        Self(Graphemes::from_raw_parts(iter, ctx))
    }

    #[inline]
    pub fn with<C2: GraphemeContextMut>(self, ctx: C2) -> TryGraphemes<I, C2> {
        TryGraphemes(self.0.with(ctx))
    }

    #[inline]
    pub const fn infallible(self) -> Graphemes<I, C>
    where
        Self: [const] Destruct,
    {
        self.0
    }
}

impl<I: Iterator<Item: GraphemeSource>, C: GraphemeContextMut> Iterator for TryGraphemes<I, C> {
    type Item = Result<Grapheme, GraphemeError>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next_impl()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<I: FusedIterator<Item: GraphemeSource>, C: GraphemeContextMut> FusedIterator
    for TryGraphemes<I, C>
{
}

impl<I: Iterator<Item: GraphemeSource>, C: GraphemeContextMut> GraphemeSources for Graphemes<I, C> {
    type IntoIter = Graphemes<I, C>;

    fn grapheme_sources(self) -> Self::IntoIter {
        self
    }
}

impl<I: Iterator<Item: GraphemeSource>, C: GraphemeContextMut> GraphemeSources
    for TryGraphemes<I, C>
{
    type IntoIter = Graphemes<I, C>;

    fn grapheme_sources(self) -> Self::IntoIter {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeSources};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn controls_never_become_cells() {
        assert_eq!("a\x1bb".graphemes().count(), 2);
        assert_eq!("a\nb".graphemes().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".grapheme_sources().count(), 3);
        // ...and the faithful view is reachable after the fact.
        assert_eq!("a\x1bb".graphemes().grapheme_sources().count(), 3);
    }

    #[test]
    fn without_a_context_a_cluster_is_replaced() {
        let glyphs: Vec<_> = FAMILY.graphemes().collect();
        assert_eq!(glyphs, [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn with_a_context_a_cluster_interns() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY.graphemes_with(&mut arena).collect();

        assert_eq!(glyphs.len(), 1);
        assert!(glyphs[0].is_extended());
        assert_eq!(arena.get(glyphs[0]).unwrap(), FAMILY);
    }

    #[test]
    fn the_fallible_tier_reports_what_the_lossy_one_substitutes() {
        let results: Vec<_> = FAMILY.try_graphemes().collect();
        assert!(matches!(
            results.as_slice(),
            [Err(GraphemeError::RequiresContext)]
        ));

        let mut arena = Arena::new();
        let results: Vec<_> = FAMILY.try_graphemes().with(&mut arena).collect();
        assert!(matches!(results.as_slice(), [Ok(g)] if g.is_extended()));
    }

    /// A `Glyphs` is an ordinary iterator of handles, so it goes back in
    /// wherever sources go — and a handle passes through minting unchanged.
    #[test]
    fn handles_round_trip_through_the_pipeline() {
        let mut arena = Arena::new();
        let once: Vec<_> = FAMILY.graphemes_with(&mut arena).collect();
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
        let results = FAMILY.try_graphemes().infallible();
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
