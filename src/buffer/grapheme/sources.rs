use crate::{
    AsCluster, Classification, Cluster, Columns, Context, Grapheme, GraphemeError, Graphemes,
    Segmentation, SegmentationExt, Source, UnwrapOr,
};
use derive_more::{Deref, DerefMut};
use std::iter;

/// A trait for [`Source`]s.
pub trait IntoSources {
    type IntoSources: Sources;

    fn into_sources(self) -> Self::IntoSources;

    fn graphemes(self) -> Graphemes<Self::IntoSources>
    where
        Self: Sized,
    {
        Graphemes::new(self.into_sources())
    }

    fn context<Ctx: Context>(self, context: Ctx) -> Graphemes<Self::IntoSources, Ctx>
    where
        Self: Sized,
    {
        Graphemes::new(self.into_sources()).with(context)
    }

    fn unwrap_or(self, default: Grapheme) -> UnwrapOr<Self::IntoSources>
    where
        Self: Sized,
    {
        UnwrapOr::new(self.into_sources(), default)
    }

    fn unwrap_or_replacement(self) -> UnwrapOr<Self::IntoSources>
    where
        Self: Sized,
    {
        self.unwrap_or(Grapheme::REPLACEMENT)
    }

    fn columns(self) -> Columns<Self::IntoSources>
    where
        Self: Sized,
    {
        Columns::new(self.into_sources())
    }
}
// impl<I: IntoIterator<Item: Source>> IntoSources for I {
//     type IntoSources = I::IntoIter;
//
//     fn into_sources(self) -> Self::IntoSources {
//         self.into_iter()
//     }
// }
impl<'a> IntoSources for &'a str {
    type IntoSources = Segmentation<'a>;

    fn into_sources(self) -> Self::IntoSources {
        self.segmentation()
    }
}
impl IntoSources for u8 {
    type IntoSources = iter::Once<u8>;
    fn into_sources(self) -> Self::IntoSources {
        iter::once(self)
    }
}
impl IntoSources for char {
    type IntoSources = iter::Once<char>;
    fn into_sources(self) -> Self::IntoSources {
        iter::once(self)
    }
}
impl IntoSources for Grapheme {
    type IntoSources = iter::Once<Grapheme>;
    fn into_sources(self) -> Self::IntoSources {
        iter::once(self)
    }
}
impl IntoSources for Option<Grapheme> {
    type IntoSources = <Self as IntoIterator>::IntoIter;
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl IntoSources for Result<Grapheme, GraphemeError> {
    type IntoSources = <Self as IntoIterator>::IntoIter;
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<S: Source> IntoSources for iter::Once<S> {
    type IntoSources = iter::Once<S>;
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}
impl<S: Source> IntoSources for &[S] {
    type IntoSources = <Self as IntoIterator>::IntoIter;
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<S: Source, const N: usize> IntoSources for [S; N] {
    type IntoSources = <Self as IntoIterator>::IntoIter;
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<'a> IntoSources for Segmentation<'a> {
    type IntoSources = Self;
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

impl<'a> IntoSources for unicode_segmentation::Graphemes<'a> {
    type IntoSources = Self;
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

/// An iterator of [`Source`]s.
pub trait Sources: Iterator<Item: Source> {
    fn next_grapheme(&mut self) -> Option<Grapheme> {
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
}
impl<I: Iterator<Item: Source>> Sources for I {}

/// An adapter for wrapping any iterator as a source of [`Source`]s.
/// ```
/// # use kosmos::{IntoSources, Sources};
/// let count = SourcesIterator("hello".chars().rev()).graphemes().count();
/// assert_eq!(count, 5);
/// ```
#[derive(Debug, Clone, Deref, DerefMut)]
pub struct AsSources<I: Iterator<Item: Source>>(pub I);
impl<I: Iterator<Item: Source>> Iterator for AsSources<I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}
impl<I: Iterator<Item: Source>> IntoSources for AsSources<I> {
    type IntoSources = I;
    fn into_sources(self) -> Self::IntoSources {
        self.0
    }
}

pub fn sources<S: IntoIterator<Item: Source>>(sources: S) -> AsSources<S::IntoIter> {
    AsSources(sources.into_iter())
}

#[cfg(test)]
mod tests {
    use super::IntoSources;
    use crate::{
        Arena, AsSources, Cluster, Context, Grapheme, GraphemeError, SegmentationExt, sources,
    };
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
        assert_eq!("a\x1bb".segmentation().graphemes().count(), 2);
        assert_eq!("a\nb".segmentation().graphemes().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".segmentation().count(), 3);
        // ...and the faithful view (controls intact) is reachable after the fact.
        assert_eq!(
            "a\x1bb"
                .segmentation()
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
            .segmentation()
            .graphemes()
            .unwrap_or(Grapheme::REPLACEMENT)
            .collect();
        assert_eq!(glyphs, [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn with_a_context_a_cluster_interns() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY
            .segmentation()
            .graphemes()
            .context(&mut arena)
            .unwrap_or(Grapheme::REPLACEMENT)
            .collect();

        assert_eq!(glyphs.len(), 1);
        assert!(glyphs[0].is_extended());
        assert_eq!(arena.get(glyphs[0]).unwrap(), FAMILY);
    }

    #[test]
    fn the_fallible_tier_reports_what_the_lossy_one_substitutes() {
        let results: Vec<_> = FAMILY.segmentation().graphemes().collect();
        assert!(matches!(
            results.as_slice(),
            [Err(GraphemeError::RequiresContext)]
        ));

        let mut arena = Arena::new();
        let results: Vec<_> = FAMILY
            .segmentation()
            .graphemes()
            .context(&mut arena)
            .collect();
        assert!(matches!(results.as_slice(), [Ok(g)] if g.is_extended()));
    }

    /// A `Glyphs` is an ordinary iterator of handles, so it goes back in
    /// wherever sources go — and a handle passes through minting unchanged.
    #[test]
    fn handles_round_trip_through_the_pipeline() {
        let mut arena = Arena::new();
        let once: Vec<_> = FAMILY
            .segmentation()
            .graphemes()
            .context(&mut arena)
            .unwrap_or_replacement()
            .collect();
        let twice: Vec<_> = sources(once.clone())
            .graphemes()
            .unwrap_or_replacement()
            .collect();

        assert_eq!(once, twice);
        assert_eq!(arena.len(), 1, "a round trip must not re-intern");
    }

    #[test]
    fn a_context_can_be_attached_late() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = FAMILY
            .segmentation()
            .graphemes()
            .context(&mut arena)
            .unwrap_or(Grapheme::REPLACEMENT)
            .collect();
        assert!(glyphs[0].is_extended());
        assert_eq!(arena.get(glyphs[0]), Some(Cluster::from(FAMILY)));

        let glyphs: Vec<_> = FAMILY
            .segmentation()
            .graphemes()
            .context(&mut arena)
            .columns()
            .collect();
        dbg!(glyphs);
    }

    #[test]
    fn lossy_restores_the_substituting_view() {
        let results = FAMILY.segmentation().graphemes().unwrap_or_replacement();
        assert_eq!(results.collect::<Vec<_>>(), [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn size_hint_bounds_the_output() {
        assert_eq!(
            "abc"
                .segmentation()
                .graphemes()
                .context(&mut Arena::new())
                .unwrap_or_replacement()
                .size_hint(),
            (3, Some(3))
        );
        assert_eq!(
            "abc"
                .segmentation()
                .graphemes()
                .context(&mut Arena::new())
                .columns()
                .size_hint(),
            (0, Some(3))
        );
        assert_eq!(
            "a\x1bb"
                .segmentation()
                .graphemes()
                .collect::<Vec<_>>()
                .len(),
            3
        );
    }
    #[test]
    fn every_family_is_accepted_by_one_bound() {
        let small: SmallVec<char, 4> = SmallVec::from_buf(['a', 'b', 'c', 'd']);
        let owned = String::from("ab");
        let cow: Cow<'_, str> = Cow::Borrowed("abc");

        // Text
        assert_eq!(count("ab"), 2);
        assert_eq!(count(owned.as_str()), 2);
        assert_eq!(count(cow.as_str()), 3);
        // A single source
        assert_eq!(count('x'), 1);
        assert_eq!(count(b'x'), 1);
        assert_eq!(count(Grapheme::SPACE), 1);
        // Containers
        assert_eq!(count(['a', 'b', 'c']), 3);
        assert_eq!(count(['a', 'b', 'c', 'd']), 4);
        assert_eq!(count(None::<Grapheme>), 0);
        assert_eq!(count(AsSources("ab".chars().rev())), 2);
        assert_eq!(count([("👍"), ("b")]), 2);
        // ...including a slice of non-`Copy` sources.
        assert_eq!(
            count(AsSources(
                "ab".segmentation().graphemes().unwrap_or_replacement()
            )),
            2
        );
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = ("a👨\u{200D}👩中").segmentation().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn glyphs_needs_no_arena_for_scalars() {
        let glyphs: Vec<_> = "a中".segmentation().unwrap_or_replacement().collect();
        assert_eq!(glyphs, [Grapheme::from('a'), Grapheme::from('中')]);
    }

    #[test]
    fn an_arena_can_be_added_after_the_fact() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = ("a👨\u{200D}👩中")
            .segmentation()
            .graphemes()
            .context(&mut arena)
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
            .segmentation()
            .graphemes()
            .unwrap_or_replacement()
            .collect();
        assert_eq!(lossy, [Grapheme::REPLACEMENT]);

        let fallible: Vec<_> = "e\u{0301}".segmentation().graphemes().collect();
        assert_eq!(fallible, [Err(crate::GraphemeError::RequiresContext)]);
    }

    #[test]
    fn qwe() {
        let mut a = "👩🏿helloworld👩🏿".graphemes().columns();

        dbg!(a.next(), a.next());
    }
}
