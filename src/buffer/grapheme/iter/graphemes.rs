use crate::{Columns, Grapheme, GraphemeContextMut, GraphemeError, IntoSources, Source, Target};
use std::iter::FusedIterator;

/// An iterator of [`Grapheme`]s.
pub trait GraphemeIterator: Iterator<Item: Target> + Sized {
    #[inline]
    fn strict(self) -> Strict<Self> {
        Strict(self)
    }
    #[inline]
    fn lossy(self) -> Lossy<Self> {
        Lossy(self)
    }

    #[inline]
    fn columns(self) -> Columns<Self> {
        Columns::new(self)
    }
}
impl<I: GraphemeIterator> IntoSources for I {
    type Sources = Self;
    #[inline]
    fn sources(self) -> Self::Sources {
        self
    }
}

#[derive(Debug, Clone)]
#[repr(transparent)]
pub struct Strict<I: Iterator<Item: Source>>(pub I);

impl<I: Iterator<Item: Source>> Iterator for Strict<I> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.0.next()?.grapheme())
    }
}
impl<I: Iterator<Item: Source>> GraphemeIterator for Strict<I> {}
impl<I: FusedIterator<Item: Source>> FusedIterator for Strict<I> {}
impl<I: ExactSizeIterator<Item: Source>> ExactSizeIterator for Strict<I> {}
/// An iterator of [`Lossy`].
#[derive(Debug, Clone)]
pub struct Lossy<I: Iterator<Item: Source>>(pub I);

impl<I: Iterator<Item: Source>> Iterator for Lossy<I> {
    type Item = Grapheme;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.0.next()?.grapheme().unwrap_or(Grapheme::REPLACEMENT))
    }
}
impl<I: Iterator<Item: Source>> GraphemeIterator for Lossy<I> {}
impl<I: Iterator<Item: Source> + FusedIterator> FusedIterator for Lossy<I> {}
impl<I: Iterator<Item: Source> + ExactSizeIterator> ExactSizeIterator for Lossy<I> {}

#[derive(Debug, Clone)]
pub struct Context<I: Iterator<Item: Source>, C: GraphemeContextMut>(pub I, pub C);

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Iterator for Context<I, C> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.1.try_insert(self.0.next()?))
    }
}

impl<I: Iterator<Item: Target>, C: GraphemeContextMut> GraphemeIterator for Context<I, C> {}
impl<I: FusedIterator<Item: Source>, C: GraphemeContextMut> FusedIterator for Context<I, C> {}
impl<I: ExactSizeIterator<Item: Source>, C: GraphemeContextMut> ExactSizeIterator
    for Context<I, C>
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContext, GraphemeIterator, IntoSources};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn controls_never_become_cells() {
        assert_eq!("a\x1bb".graphemes().count(), 2);
        assert_eq!("a\nb".graphemes().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".sources().count(), 3);
        // ...and the faithful view (controls intact) is reachable after the fact.
        assert_eq!("a\x1bb".graphemes().count(), 3);
    }

    #[test]
    fn without_a_context_a_cluster_is_replaced() {
        let glyphs: Vec<_> = FAMILY.graphemes().lossy().collect();
        assert_eq!(glyphs, [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn with_a_context_a_cluster_interns() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY.graphemes().context(&mut arena).lossy().collect();

        assert_eq!(glyphs.len(), 1);
        assert!(glyphs[0].is_extended());
        assert_eq!(arena.get(glyphs[0]).unwrap(), FAMILY);
    }

    #[test]
    fn the_fallible_tier_reports_what_the_lossy_one_substitutes() {
        let results: Vec<_> = FAMILY.graphemes().collect();
        assert!(matches!(
            results.as_slice(),
            [Err(GraphemeError::RequiresContext)]
        ));

        let mut arena = Arena::new();
        let results: Vec<_> = FAMILY.graphemes().context(&mut arena).collect();
        assert!(matches!(results.as_slice(), [Ok(g)] if g.is_extended()));
    }

    /// A `Glyphs` is an ordinary iterator of handles, so it goes back in
    /// wherever sources go — and a handle passes through minting unchanged.
    #[test]
    fn handles_round_trip_through_the_pipeline() {
        let mut arena = Arena::new();
        let once: Vec<_> = FAMILY.graphemes().context(&mut arena).lossy().collect();
        let twice: Vec<_> = once.clone().graphemes().lossy().collect();

        assert_eq!(once, twice);
        assert_eq!(arena.len(), 1, "a round trip must not re-intern");
    }

    #[test]
    fn a_context_can_be_attached_late() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY.graphemes().context(&mut arena).lossy().collect();
        assert!(glyphs[0].is_extended());
    }

    #[test]
    fn lossy_restores_the_substituting_view() {
        let results = FAMILY.graphemes().lossy();
        assert_eq!(results.collect::<Vec<_>>(), [Grapheme::REPLACEMENT]);
    }

    /// Dropping controls means the lower bound is worthless, but the upper one
    /// still preallocates correctly.
    #[test]
    fn size_hint_bounds_the_output() {
        assert_eq!(
            "abc"
                .graphemes()
                .context(&mut Arena::new())
                .lossy()
                .size_hint(),
            (0, Some(3))
        );
        assert_eq!("a\x1bb".graphemes().collect::<Vec<_>>().len(), 2);
    }
}
