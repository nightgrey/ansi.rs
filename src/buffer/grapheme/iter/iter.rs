use crate::{Grapheme, GraphemeContext, GraphemeContextMut, GraphemeError, IntoSources, Source};
use std::iter::FusedIterator;
use std::marker::Destruct;

#[derive(Debug, Clone)]
pub struct Contextual<I: Iterator<Item: Source>, C: GraphemeContextMut>(pub I, pub C);

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Iterator for Contextual<I, C> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.1.try_insert(self.0.next()?))
    }
}
impl<I: FusedIterator<Item: Source>, C: GraphemeContextMut> FusedIterator for Contextual<I, C> {}
impl<I: ExactSizeIterator<Item: Source>, C: GraphemeContextMut> ExactSizeIterator
    for Contextual<I, C>
{
}
impl<I: Iterator<Item: Source>, C: GraphemeContextMut> IntoSources for Contextual<I, C> {
    type IntoSources = Self;

    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

/// An iterator of [`Loose`].
#[derive(Debug, Clone)]
#[repr(transparent)]
pub struct Loose<I: Iterator<Item: Source>>(pub I);

impl<I: Iterator<Item: Source>> Loose<I> {}

impl<I: Iterator<Item: Source>> Iterator for Loose<I> {
    type Item = Grapheme;
    fn next(&mut self) -> Option<Self::Item> {
        Some(
            self.0
                .next()?
                .try_grapheme()
                .unwrap_or(Grapheme::REPLACEMENT),
        )
    }
}
impl<I: FusedIterator<Item: Source>> FusedIterator for Loose<I> {}
impl<I: ExactSizeIterator<Item: Source>> ExactSizeIterator for Loose<I> {}
impl<I: Iterator<Item: Source>> IntoSources for Loose<I> {
    type IntoSources = Self;

    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

#[derive(Debug, Clone)]
#[repr(transparent)]
pub struct Strict<I: Iterator<Item: Source>>(pub I);

impl<I: Iterator<Item: Source>> Iterator for Strict<I> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.0.next()?.try_grapheme())
    }
}
impl<I: FusedIterator<Item: Source>> FusedIterator for Strict<I> {}
impl<I: ExactSizeIterator<Item: Source>> ExactSizeIterator for Strict<I> {}

impl<I: Iterator<Item: Source>> IntoSources for Strict<I> {
    type IntoSources = Self;

    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, IntoSources, Sources};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn controls_never_become_cells() {
        assert_eq!("a\x1bb".graphemes().count(), 2);
        assert_eq!("a\nb".graphemes().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".into_sources().count(), 3);
        // ...and the faithful view (controls intact) is reachable after the fact.
        assert_eq!("a\x1bb".graphemes().try_graphemes().count(), 3);
    }

    #[test]
    fn without_a_context_a_cluster_is_replaced() {
        let glyphs: Vec<_> = FAMILY.graphemes().collect();
        assert_eq!(glyphs, [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn with_a_context_a_cluster_interns() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY.graphemes().context(&mut arena).loose().collect();

        assert_eq!(glyphs.len(), 1);
        assert!(glyphs[0].is_extended());
        assert_eq!(arena.get(glyphs[0]).unwrap(), FAMILY);
    }

    #[test]
    fn the_fallible_tier_reports_what_the_lossy_one_substitutes() {
        let results: Vec<_> = FAMILY.graphemes().try_graphemes().collect();
        assert!(matches!(
            results.as_slice(),
            [Err(GraphemeError::RequiresContext)]
        ));

        let mut arena = Arena::new();
        let results: Vec<_> = FAMILY.context(&mut arena).collect();
        assert!(matches!(results.as_slice(), [Ok(g)] if g.is_extended()));
    }

    /// A `Glyphs` is an ordinary iterator of handles, so it goes back in
    /// wherever sources go — and a handle passes through minting unchanged.
    #[test]
    fn handles_round_trip_through_the_pipeline() {
        let mut arena = Arena::new();
        let once: Vec<_> = FAMILY.graphemes().context(&mut arena).loose().collect();
        let twice: Vec<_> = once.clone().graphemes().collect();

        assert_eq!(once, twice);
        assert_eq!(arena.len(), 1, "a round trip must not re-intern");
    }

    #[test]
    fn a_context_can_be_attached_late() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY.graphemes().context(&mut arena).loose().collect();
        assert!(glyphs[0].is_extended());
    }

    #[test]
    fn lossy_restores_the_substituting_view() {
        let results = FAMILY.try_graphemes().loose();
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
