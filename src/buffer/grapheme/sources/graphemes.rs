//! [`Graphemes`] — sources in, handles out, with the arena riding along.
//!
//! This is the only place a run of text becomes a run of
//! [`Grapheme`]s, and it carries its own [context](GraphemeContextMut). That is
//! what lets every consumer take *sources* and no separate `&mut Arena`
//! parameter:
//!
//! ```
//! # use kosmos::{Arena, Buffer, Graphemes, Sources};
//! let mut buffer = Buffer::new(20, 2);
//! let mut arena = Arena::new();
//!
//! // No arena: single scalars mint inline, a cluster would be REPLACEMENT.
//! buffer.line(0, "hello", None);
//! // With one: extended clusters intern and render.
//! buffer.line(1, Graphemes::extended("héllo 👨\u{200D}👩", &mut arena), None);
//! ```
//!
//! A `Graphemes` is itself an `Iterator<Item = Grapheme>` and a
//! [`Grapheme`] is a [`Source`], so it satisfies [`Sources`] by returning
//! itself — the context rides along with it, and re-wrapping one costs
//! nothing (a handle passes through minting unchanged).

use crate::{Grapheme, GraphemeContextMut, GraphemeError, Null, Source, Sources};
use std::iter::FusedIterator;

/// A handle per source, with controls dropped and a context to intern into.
///
/// Errors become [`Grapheme::REPLACEMENT`], which keeps the row's columns
/// aligned — see [`Source::extended`](crate::Source::extended). Use
/// [`fallible`](Self::fallible) to see them instead.
#[derive(Debug, Clone, Copy)]
pub struct Graphemes<I, C = Null> {
    pub(crate) iter: I,
    pub(crate) ctx: C,
}

impl<I: Iterator<Item: Source>> Graphemes<I, Null> {
    /// Mint from anything [`Sources`], without an arena.
    #[inline]
    pub fn inline<S: Sources<Iter = I>>(sources: S) -> Self {
        Self {
            iter: sources.into_sources(),
            ctx: Null,
        }
    }

    /// [`inline`](Self::inline), with the errors surfaced.
    #[inline]
    pub fn try_inline<S: Sources<Iter = I>>(sources: S) -> TryGraphemes<I> {
        Self::inline(sources).fallible()
    }
}

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Graphemes<I, C> {
    /// Attach a context, replacing whatever this iterator had.
    ///
    /// The idiom for a consumer that owns an arena and is handed bare sources:
    ///
    /// ```
    /// # use kosmos::{Arena, Sources};
    /// # let mut arena = Arena::new();
    /// for grapheme in "text".graphemes().with_context(&mut arena) {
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
    pub const fn fallible(self) -> TryGraphemes<I, C> {
        TryGraphemes(self)
    }

    /// The sources this was built from, unminted.
    #[inline]
    pub fn into_inner(self) -> I {
        self.iter
    }

    /// Mint from anything [`Sources`], interning what needs an arena.
    ///
    /// `ctx` is taken by value, so `&mut arena` works (a `&mut C` is itself a
    /// [`GraphemeContextMut`]) and the borrow lives exactly as long as the
    /// iterator does.
    #[inline]
    pub fn extended<S: Sources<Iter = I>>(sources: S, ctx: C) -> Self {
        Self {
            iter: sources.into_sources(),
            ctx,
        }
    }

    /// [`extended`](Self::extended), with the errors surfaced.
    #[inline]
    pub fn try_extended<S: Sources<Iter = I>>(sources: S, ctx: C) -> TryGraphemes<I, C> {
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
    /// the right one for [`Sources::into_sources`](crate::Sources::into_sources),
    /// which mints nothing; this is the render path.
    #[inline]
    fn next_impl(&mut self) -> Option<Result<Grapheme, GraphemeError>> {
        loop {
            let item = self.iter.next()?;
            let encoded = item.try_extended(&mut self.ctx);

            if matches!(encoded, Ok(grapheme) if grapheme.is_control()) {
                continue;
            }

            return Some(encoded);
        }
    }
}

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Iterator for Graphemes<I, C> {
    type Item = Grapheme;

    #[inline]
    fn next(&mut self) -> Option<Grapheme> {
        self.next_impl().map(|r| r.unwrap_or(Grapheme::REPLACEMENT))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        // Controls are dropped, so only the upper bound survives.
        (0, self.iter.size_hint().1)
    }
}

impl<I: FusedIterator<Item: Source>, C: GraphemeContextMut> FusedIterator for Graphemes<I, C> {}

/// [`Graphemes`] with the errors surfaced instead of substituted.
#[derive(Debug, Clone, Copy)]
pub struct TryGraphemes<I, C = Null>(pub(crate) Graphemes<I, C>);

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> TryGraphemes<I, C> {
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

impl<I: Iterator<Item: Source>> TryGraphemes<I, Null> {
    /// Mint from anything [`Sources`], without an arena.
    #[inline]
    pub fn inline<S: Sources<Iter = I>>(sources: S) -> Self {
        Self(Graphemes::inline(sources))
    }
}

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> TryGraphemes<I, C> {
    /// Mint from anything [`Sources`], interning what needs an arena.
    #[inline]
    pub fn extended<S: Sources<Iter = I>>(sources: S, ctx: C) -> Self {
        Self(Graphemes::extended(sources, ctx))
    }
}
impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Iterator for TryGraphemes<I, C> {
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

impl<I: FusedIterator<Item: Source>, C: GraphemeContextMut> FusedIterator for TryGraphemes<I, C> {}

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Sources for Graphemes<I, C> {
    // Already minted: return *self*, not the raw iterator — the context must
    // ride along, and a handle passes through re-minting unchanged, so the
    // ordinary `graphemes()` below is a no-op rather than a re-mint that
    // would silently drop the arena and degrade clusters to REPLACEMENT.
    type Iter = Self;

    fn into_sources(self) -> Self::Iter {
        self
    }
}

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Sources for TryGraphemes<I, C> {
    // The lossy view: errors become REPLACEMENT, the context survives.
    type Iter = Graphemes<I, C>;

    fn into_sources(self) -> Self::Iter {
        self.0
    }
}


/// Iterator that flattens graphemes into individual cells.
///
/// Each input `Grapheme` occupies `column_width()` cells. The first cell is the
/// grapheme itself, the remaining cells are `Grapheme::CONTINUATION`.
pub struct Flatten<I> {
    /// The graphemes being flattened.
    source: I,
    /// Whether continuation cells are still being emitted.
    state: State,
    /// Column index of the next cell to yield.
    pos: usize,
}

enum State {
    Idle,
    Continuation { remaining: u8 },
}

impl<I> Flatten<I>
where
    I: Iterator<Item = Grapheme>,
{
    /// Create a [`Flatten`] from any source of `Grapheme`s.
    pub fn new<S>(source: S) -> Self
    where
        S: IntoIterator<Item = Grapheme, IntoIter = I>,
    {
        Self {
            source: source.into_iter(),
            state: State::Idle,
            pos: 0,
        }
    }
}

impl<I> Iterator for Flatten<I>
where
    I: Iterator<Item = Grapheme>,
{
    type Item = (usize, Grapheme);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match self.state {
                State::Idle => {
                    // Get the next grapheme from the underlying source.
                    let grapheme = self.source.next()?;
                    let width = grapheme.column_width();
                    // Continuation cells needed after the first one.
                    let remaining = width.saturating_sub(1);
                    let pos = self.pos;
                    self.pos += 1;
                    self.state = State::Continuation { remaining };
                    return Some((pos, grapheme));
                }
                State::Continuation { remaining } => {
                    if remaining == 0 {
                        // All continuations emitted; go back to Idle.
                        self.state = State::Idle;
                        continue;
                    }

                    let pos = self.pos;
                    self.pos += 1;
                    self.state = State::Continuation {
                        remaining: remaining - 1,
                    };
                    return Some((pos, Grapheme::CONTINUATION));
                }
            }
        }
    }
}

// If the underlying iterator is fused, we can also be fused.
impl<I> FusedIterator for Flatten<I> where I: Iterator<Item = Grapheme> + FusedIterator {}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::Arena;

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn controls_never_become_cells() {
        assert_eq!("a\x1bb".graphemes().count(), 2);
        assert_eq!("a\nb".graphemes().count(), 2);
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

    /// A `Graphemes` is an ordinary iterator of handles, so it goes back in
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
        let handles: Vec<_> = FAMILY.graphemes().with_context(&mut arena).collect();
        assert!(handles[0].is_extended());
    }

    /// Dropping controls means the lower bound is worthless, but the upper one
    /// still preallocates correctly.
    #[test]
    fn size_hint_bounds_the_output() {
        assert_eq!("abc".graphemes().size_hint(), (0, Some(3)));
        assert_eq!("a\x1bb".graphemes().collect::<Vec<_>>().len(), 2);
    }
}
