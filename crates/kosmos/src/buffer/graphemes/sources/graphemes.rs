//! [`Graphemes`] — sources in, handles out, with the arena riding along.
//!
//! This is the only place a run of text becomes a run of
//! [`Grapheme`]s, and it carries its own [context](GraphemeContextMut). That is
//! what lets every consumer take *sources* and no separate `&mut Arena`
//! parameter:
//!
//! ```
//! # use kosmos::{Arena, Buffer, Graphemes, IntoSources};
//! let mut buffer = Buffer::new(20, 2);
//! let mut arena = Arena::new();
//!
//! // No arena: single scalars mint inline, a cluster would be REPLACEMENT.
//! buffer.set_line(0, "hello", None);
//! // With one: extended clusters intern and render.
//! buffer.set_line(1, Graphemes::extended("héllo 👨\u{200D}👩", &mut arena), None);
//! ```
//!
//! Because `Encoded` is itself an `Iterator<Item = Grapheme>` and a
//! `Grapheme` is an [`IntoSource`], it satisfies [`IntoSources`] through the
//! ordinary iterator impl — there is no special case anywhere downstream, and
//! re-wrapping one costs nothing (a handle passes through minting unchanged).

use crate::{Grapheme, GraphemeContextMut, GraphemeError, Null, IntoSource, IntoSources};
use std::iter::FusedIterator;

/// A handle per source, with controls dropped and a context to intern into.
///
/// Errors become [`Grapheme::REPLACEMENT`], which keeps the row's columns
/// aligned — see [`Source::extended`](crate::Source::extended). Use
/// [`fallible`](Self::fallible) to see them instead.
#[derive(Debug, Clone, Copy)]
pub struct Graphemes<I, C = Null> {
    iter: I,
    ctx: C,
}

impl<I, C> Graphemes<I, C> {
    /// Attach a context, replacing whatever this iterator had.
    ///
    /// The idiom for a consumer that owns an arena and is handed bare sources:
    ///
    /// ```
    /// # use kosmos::{Arena, IntoSources};
    /// # let mut arena = Arena::new();
    /// for grapheme in "text".encode().with_context(&mut arena) {
    ///     let _ = grapheme;
    /// }
    /// ```
    #[inline]
    pub fn with_context<C2: GraphemeContextMut>(self, ctx: C2) -> Graphemes<I, C2> {
        Graphemes {
            iter: self.iter,
            ctx,
        }
    }

    /// Surface minting errors instead of substituting
    /// [`Grapheme::REPLACEMENT`].
    #[inline]
    pub fn fallible(self) -> TryGraphemes<I, C> {
        TryGraphemes(self)
    }

    /// The sources this was built from, unminted.
    #[inline]
    pub fn into_inner(self) -> I {
        self.iter
    }
}

impl<I: Iterator<Item: IntoSource>> Graphemes<I> {
    /// Wrap an iterator of sources directly. No arena: a cluster that needs one
    /// comes out as [`Grapheme::REPLACEMENT`].
    #[inline]
    pub fn new(iter: I) -> Self {
        Self {
            iter,
            ctx: Null,
        }
    }

    /// Mint from anything [`IntoSources`], without an arena.
    #[inline]
    pub fn inline<S: IntoSources<K, Iter = I>, K>(sources: S) -> Self {
        Self {
            iter: sources.into_sources(),
            ctx: Null,
        }
    }

    /// [`inline`](Self::inline), with the errors surfaced.
    #[inline]
    pub fn try_inline<S: IntoSources<K, Iter = I>, K>(sources: S) -> TryGraphemes<I> {
        Self::inline(sources).fallible()
    }
}

impl<I: Iterator<Item: IntoSource>, C: GraphemeContextMut> Graphemes<I, C> {
    /// Mint from anything [`IntoSources`], interning what needs an arena.
    ///
    /// `ctx` is taken by value, so `&mut arena` works (a `&mut C` is itself a
    /// [`GraphemeContextMut`]) and the borrow lives exactly as long as the
    /// iterator does.
    #[inline]
    pub fn extended<S: IntoSources<K, Iter = I>, K>(sources: S, ctx: C) -> Self {
        Self {
            iter: sources.into_sources(),
            ctx,
        }
    }

    /// [`extended`](Self::extended), with the errors surfaced.
    #[inline]
    pub fn try_extended<S: IntoSources<K, Iter = I>, K>(sources: S, ctx: C) -> TryGraphemes<I, C> {
        Self::extended(sources, ctx).fallible()
    }

    /// The next mintable source's handle — controls skipped, errors intact.
    ///
    /// The one place the loop lives; both iterators are this plus an error
    /// policy.
    ///
    /// Controls are dropped **after** minting, by testing the handle's class
    /// tag. That looks like the wasteful order and is the cheap one: minting
    /// classifies anyway, so the tag bit is already paid for, while
    /// [`Source::is_control`](crate::Source::is_control) would classify the
    /// cluster a second time — 424ns against 222ns on a 120-column ASCII row,
    /// i.e. the whole per-frame text cost, doubled. The source-level test is
    /// the right one for [`IntoSources::sources`](crate::IntoSources::sources),
    /// which mints nothing; this is the render path.
    #[inline]
    fn next_impl(&mut self) -> Option<Result<Grapheme, GraphemeError>> {
        loop {
            let item = self.iter.next()?;
            let encoded = item.into_source().try_extended(&mut self.ctx);

            if matches!(encoded, Ok(grapheme) if grapheme.is_control()) {
                continue;
            }

            return Some(encoded);
        }
    }
}

impl<I: Iterator<Item: IntoSource>, C: GraphemeContextMut> Iterator for Graphemes<I, C> {
    type Item = Grapheme;

    #[inline]
    fn next(&mut self) -> Option<Grapheme> {
        Some(self.next_impl()?.unwrap_or(Grapheme::REPLACEMENT))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        // Controls are dropped, so only the upper bound survives.
        (0, self.iter.size_hint().1)
    }
}

impl<I: FusedIterator<Item: IntoSource>, C: GraphemeContextMut> FusedIterator for Graphemes<I, C> {}

/// [`Graphemes`] with the errors surfaced instead of substituted.
#[derive(Debug, Clone, Copy)]
pub struct TryGraphemes<I, C = Null>(Graphemes<I, C>);

impl<I, C> TryGraphemes<I, C> {

    /// Substitute [`Grapheme::REPLACEMENT`] for errors after all.
    #[inline]
    pub fn or_replacement(self) -> Graphemes<I, C> {
        self.0
    }

    /// Attach a context, replacing whatever this iterator had.
    #[inline]
    pub fn with_context<C2: GraphemeContextMut>(self, ctx: C2) -> TryGraphemes<I, C2> {
        TryGraphemes(self.0.with_context(ctx))
    }
}
impl<I: Iterator<Item: IntoSource>> TryGraphemes<I, Null> {
    /// Wrap an iterator of sources directly. No arena: a cluster that needs one
    /// comes out as [`Grapheme::REPLACEMENT`].
    #[inline]
    pub fn new(sources: I) -> Self {
        Self(Graphemes::new(sources))
    }
    /// Mint from anything [`IntoSources`], without an arena.
    #[inline]
    pub fn inline<S: IntoSources<K, Iter = I>, K>(sources: S) -> Self {
        Self(Graphemes::extended(sources, Null))
    }
}
impl<I: Iterator<Item: IntoSource>, C: GraphemeContextMut> TryGraphemes<I, C> {
    /// [`inline`](Self::inline), with the errors surfaced.
    #[inline]
    pub fn extended<S: IntoSources<K, Iter = I>, K>(sources: S, ctx: C) -> Self {
        Self(Graphemes::extended(sources, ctx))
    }
}
impl<I: Iterator<Item: IntoSource>, C: GraphemeContextMut> Iterator for TryGraphemes<I, C> {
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

impl<I: FusedIterator<Item: IntoSource>, C: GraphemeContextMut> FusedIterator
for TryGraphemes<I, C>
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContext};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn controls_never_become_cells() {
        assert_eq!("a\x1bb".encode().count(), 2);
        assert_eq!("a\nb".encode().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".into_sources().count(), 3);
    }

    #[test]
    fn without_a_context_a_cluster_is_replaced() {
        let handles: Vec<_> = Graphemes::inline(FAMILY).collect();
        assert_eq!(handles, [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn with_a_context_a_cluster_interns() {
        let mut arena = Arena::new();
        let handles: Vec<_> = Graphemes::extended(FAMILY, &mut arena).collect();

        assert_eq!(handles.len(), 1);
        assert!(handles[0].is_extended());
        assert_eq!(arena.get(handles[0]).unwrap(), FAMILY);
    }

    #[test]
    fn the_fallible_tier_reports_what_the_lossy_one_substitutes() {
        let results: Vec<_> = Graphemes::try_inline(FAMILY).collect();
        assert!(matches!(
            results.as_slice(),
            [Err(GraphemeError::AllocationRequested { .. })]
        ));

        let mut arena = Arena::new();
        let results: Vec<_> = Graphemes::try_extended(FAMILY, &mut arena).collect();
        assert!(matches!(results.as_slice(), [Ok(g)] if g.is_extended()));
    }

    /// A `Encoded` is an ordinary iterator of handles, so it goes back in
    /// wherever sources go — and a handle passes through minting unchanged.
    #[test]
    fn handles_round_trip_through_the_pipeline() {
        let mut arena = Arena::new();
        let once: Vec<_> = Graphemes::extended(FAMILY, &mut arena).collect();
        let twice: Vec<_> = Graphemes::inline(once.clone()).collect();

        assert_eq!(once, twice);
        assert_eq!(arena.len(), 1, "a round trip must not re-intern");
    }

    #[test]
    fn a_context_can_be_attached_late() {
        let mut arena = Arena::new();
        let handles: Vec<_> = FAMILY.encode().with_context(&mut arena).collect();
        assert!(handles[0].is_extended());
    }

    /// Dropping controls means the lower bound is worthless, but the upper one
    /// still preallocates correctly.
    #[test]
    fn size_hint_bounds_the_output() {
        assert_eq!("abc".encode().size_hint(), (0, Some(3)));
        assert_eq!("a\x1bb".encode().collect::<Vec<_>>().len(), 2);
    }
}
