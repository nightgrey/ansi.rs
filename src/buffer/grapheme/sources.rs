use crate::{
    AsCluster, Classification, Context, Grapheme, GraphemeError, GraphemesIterator, Mint,
    SegmentationExt, Source,
};

/// A trait for [`Source`]s.
pub trait IntoSources: IntoIterator<Item: Source> + Sized {
    type IntoSources: Iterator<Item: Source>;
    fn into_sources(self) -> Self::IntoSources;

    fn graphemes(self) -> Mint<Self::IntoSources>
    where
        Self: Sized,
    {
        Mint::new(self)
    }
}

impl<I> IntoSources for I
where
    I: IntoIterator,
    I::Item: Source,
{
    type IntoSources = I::IntoIter;
    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
/// An iterator of [`Source`]s.
pub trait Sources: Iterator<Item: Source> {
    fn next_grapheme_or_skip(&mut self) -> Option<Grapheme> {
        match self.next().map(|source| source.grapheme()) {
            Some(Ok(grapheme)) => Some(grapheme),
            Some(Err(_)) => None,
            None => None,
        }
    }
    fn next_grapheme_or(&mut self, default: Grapheme) -> Option<Grapheme> {
        match self.next().map(|source| source.grapheme()) {
            Some(Ok(grapheme)) => Some(grapheme),
            Some(Err(_)) => Some(default),
            None => None,
        }
    }
    fn next_grapheme_or_replacement(&mut self) -> Option<Grapheme> {
        self.next_grapheme_or(Grapheme::REPLACEMENT)
    }
}
impl<I: Iterator<Item: Source>> Sources for I {}

#[cfg(test)]
mod tests {
    use super::IntoSources;
    use crate::{Arena, Context, Grapheme, GraphemeError, GraphemesIterator, SegmentationExt};
    use smallvec::SmallVec;
    use std::borrow::Cow;

    /// Every family, exercised through one generic bound. The container impls
    /// used to recurse until the stack gave out (the `sources` naming), so
    /// merely *calling* each one is the regression guard.
    fn count(sources: impl IntoSources) -> usize {
        sources.graphemes().count()
    }

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn columns_filters_controls() {
        assert_eq!("a\x1bb".segment().graphemes().columns().count(), 2);
        assert_eq!("a\nb".segment().graphemes().columns().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".segment().count(), 3);
        // ...and the faithful view (controls intact) is reachable after the fact.
        assert_eq!(
            "a\x1bb"
                .segment()
                .graphemes()
                .columns()
                .into_sources()
                .count(),
            3
        );
    }

    #[test]
    fn without_a_context_a_cluster_is_replaced() {
        let glyphs: Vec<_> = FAMILY
            .segment()
            .graphemes()
            .unwrap_or(Grapheme::REPLACEMENT)
            .collect();
        assert_eq!(glyphs, [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn with_a_context_a_cluster_interns() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY
            .segment()
            .graphemes()
            .with(&mut arena)
            .unwrap_or(Grapheme::REPLACEMENT)
            .collect();

        assert_eq!(glyphs.len(), 1);
        assert!(glyphs[0].is_extended());
        assert_eq!(arena.get(glyphs[0]).unwrap(), FAMILY);
    }

    #[test]
    fn the_fallible_tier_reports_what_the_lossy_one_substitutes() {
        let results: Vec<_> = FAMILY.segment().graphemes().collect();
        assert!(matches!(
            results.as_slice(),
            [Err(GraphemeError::RequiresContext)]
        ));

        let mut arena = Arena::new();
        let results: Vec<_> = FAMILY.segment().graphemes().with(&mut arena).collect();
        assert!(matches!(results.as_slice(), [Ok(g)] if g.is_extended()));
    }

    /// A `Glyphs` is an ordinary iterator of handles, so it goes back in
    /// wherever sources go — and a handle passes through minting unchanged.
    #[test]
    fn handles_round_trip_through_the_pipeline() {
        let mut arena = Arena::new();
        let once: Vec<_> = FAMILY
            .segment()
            .graphemes()
            .with(&mut arena)
            .unwrap_or_replacement()
            .collect();
        let twice: Vec<_> = (once.clone().iter())
            .graphemes()
            .unwrap_or_replacement()
            .collect();

        assert_eq!(once, twice);
        assert_eq!(arena.len(), 1, "a round trip must not re-intern");
    }

    #[test]
    fn lossy_restores_the_substituting_view() {
        let results = FAMILY.segment().graphemes().unwrap_or_replacement();
        assert_eq!(results.collect::<Vec<_>>(), [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn size_hint_bounds_the_output() {
        assert_eq!(
            "abc"
                .segment()
                .graphemes()
                .with(&mut Arena::new())
                .unwrap_or_replacement()
                .size_hint(),
            (3, Some(3))
        );
        assert_eq!(
            "abc"
                .segment()
                .graphemes()
                .with(&mut Arena::new())
                .columns()
                .size_hint(),
            (0, None)
        );
        assert_eq!("a\x1bb".segment().graphemes().collect::<Vec<_>>().len(), 3);
    }
    #[test]
    fn every_family_is_accepted_by_one_bound() {
        let small: SmallVec<char, 4> = SmallVec::from_buf(['a', 'b', 'c', 'd']);
        let owned = String::from("ab");
        let cow: Cow<'_, str> = Cow::Borrowed("abc");

        // Text
        assert_eq!(count("ab".segment()), 2);
        assert_eq!(count(owned.as_str().segment()), 2);
        assert_eq!(count(cow.as_str().segment()), 3);
        // A single source
        assert_eq!(count(['x']), 1);
        assert_eq!(count([b'x']), 1);
        assert_eq!(count([Grapheme::SPACE]), 1);
        // Containers
        assert_eq!(count(['a', 'b', 'c']), 3);
        assert_eq!(count(['a', 'b', 'c', 'd']), 4);
        assert_eq!(count(("ab".chars().rev())), 2);
        assert_eq!(count([("👍"), ("b")]), 2);
        // ...including a slice of non-`Copy` sources.
        assert_eq!(
            count(("ab".segment().graphemes().unwrap_or_replacement())),
            2
        );
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = ("a👨\u{200D}👩中").segment().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn glyphs_needs_no_arena_for_scalars() {
        let glyphs: Vec<_> = "a中"
            .segment()
            .graphemes()
            .unwrap_or_replacement()
            .collect();
        assert_eq!(glyphs, [Grapheme::from('a'), Grapheme::from('中')]);
    }

    #[test]
    fn an_arena_can_be_added_after_the_fact() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = ("a👨\u{200D}👩中")
            .segment()
            .graphemes()
            .with(&mut arena)
            .unwrap_or_replacement()
            .collect();

        assert_eq!(glyphs.len(), 3);
        assert!(glyphs[0].is_inline());
        assert!(glyphs[1].is_extended(), "a ZWJ sequence must intern");
        assert!(glyphs[2].is_inline());
        assert_eq!(arena.len(), 1, "and only that one reaches the arena");
    }

    #[test]
    fn the_lossy_door_substitutes_what_the_fallible_one_reports() {
        let lossy: Vec<_> = "e\u{0301}"
            .segment()
            .graphemes()
            .unwrap_or_replacement()
            .collect();
        assert_eq!(lossy, [Grapheme::REPLACEMENT]);

        let fallible: Vec<_> = "e\u{0301}".segment().graphemes().collect();
        assert_eq!(fallible, [Err(crate::GraphemeError::RequiresContext)]);
    }
}
