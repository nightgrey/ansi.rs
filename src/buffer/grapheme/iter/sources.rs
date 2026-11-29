use crate::{
    AsCluster, Classifiable, Clusters, Columns, Context, Grapheme, GraphemeContextMut,
    GraphemeError, Graphemes, Limit, Lossy, Source, Target,
};
use derive_more::{Deref, DerefMut};
use std::iter;
use std::str::Chars;

/// An iterator of [`Source`]s.
pub trait IntoSources {
    type Sources: Iterator<Item: Source>;
    type Targets: Iterator<Item: Target>;

    fn sources(self) -> Self::Sources;
    fn targets(self) -> Self::Targets;

    fn graphemes(self) -> Graphemes<Self::Sources>
    where
        Self: Sized,
    {
        Graphemes(self.sources())
    }

    fn context<C: GraphemeContextMut>(self, context: C) -> Context<Self::Sources, C>
    where
        Self: Sized,
    {
        Context(self.sources(), context)
    }
    #[inline]
    fn lossy(self) -> Lossy<Self::Targets>
    where
        Self: Sized,
    {
        Lossy(self.targets())
    }
    #[inline]
    fn columns(self) -> Columns<Self::Targets>
    where
        Self: Sized,
    {
        Columns::new(self.targets())
    }
}

impl<I: Iterator<Item: Source>> IntoSources for Graphemes<I> {
    type Sources = I;
    type Targets = Self;
    fn sources(self) -> Self::Sources {
        self.0
    }
    fn targets(self) -> Self::Targets {
        self
    }
}
impl<I: Iterator<Item: Source>> IntoSources for Lossy<I> {
    type Sources = I;
    type Targets = Self;
    fn sources(self) -> Self::Sources {
        self.0
    }
    fn targets(self) -> Self::Targets {
        self
    }
}
impl<I: Iterator<Item: Source>> IntoSources for Columns<I> {
    type Sources = I;
    type Targets = Self;
    fn sources(self) -> Self::Sources {
        self.inner
    }
    fn targets(self) -> Self::Targets {
        self
    }
}
impl<I: Iterator<Item: Source>> IntoSources for Limit<I> {
    type Sources = I;
    type Targets = Self;
    fn sources(self) -> Self::Sources {
        self.inner.inner
    }
    fn targets(self) -> Self::Targets {
        self
    }
}
impl<I: Iterator<Item: Source>, C: GraphemeContextMut> IntoSources for Context<I, C> {
    type Sources = I;
    type Targets = Self;
    fn sources(self) -> Self::Sources {
        self.0
    }
    fn targets(self) -> Self::Targets {
        self
    }
}

impl<S: Source> IntoSources for iter::Once<S> {
    type Sources = Self;
    type Targets = Graphemes<Self::Sources>;
    #[inline]
    fn sources(self) -> Self::Sources {
        self
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}
impl<S: Source> IntoSources for Option<S> {
    type Sources = std::option::IntoIter<S>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}
impl<'a, S: Source> IntoSources for &'a Vec<S> {
    type Sources = std::slice::Iter<'a, S>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}
impl<'a, S: Source> IntoSources for &'a [S] {
    type Sources = std::slice::Iter<'a, S>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}
impl<S: Source, const N: usize> IntoSources for [S; N] {
    type Sources = std::array::IntoIter<S, N>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}

impl IntoSources for char {
    type Sources = iter::Once<Self>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        iter::once(self)
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}
impl IntoSources for u8 {
    type Sources = iter::Once<Self>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        iter::once(self)
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}
impl IntoSources for Grapheme {
    type Sources = iter::Once<Self>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        iter::once(self)
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}

impl<'a> IntoSources for &'a str {
    type Sources = Clusters<'a>;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        Clusters::new(self)
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}

impl<'a> IntoSources for Chars<'a> {
    type Sources = Self;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}

impl<'a> IntoSources for unicode_segmentation::Graphemes<'a> {
    type Sources = Self;
    type Targets = Graphemes<Self::Sources>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}

/// An adapter for wrapping any iterator as a source of [`Source`]s.
/// ```
/// # use kosmos::{IntoSources, AsSources};
/// let count = AsSources("hello".chars().rev()).graphemes().count();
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
    type Sources = I;
    type Targets = Graphemes<Self::Sources>;

    fn sources(self) -> I {
        self.0
    }
    fn targets(self) -> Self::Targets {
        Graphemes(self.sources())
    }
}

pub fn sources<S: IntoSources>(sources: S) -> AsSources<S::Sources> {
    AsSources(sources.sources())
}

#[cfg(test)]
mod tests {
    use super::{AsSources, IntoSources};
    use crate::{Arena, Cluster, Grapheme, GraphemeContext, GraphemeError};
    use smallvec::SmallVec;
    use std::borrow::Cow;

    /// Every family, exercised through one generic bound. The container impls
    /// used to recurse until the stack gave out (the `sources` naming), so
    /// merely *calling* each one is the regression guard.
    fn count(sources: impl IntoSources) -> usize {
        sources.sources().count()
    }

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn columns_filters_controls() {
        assert_eq!("a\x1bb".graphemes().columns().count(), 2);
        assert_eq!("a\nb".graphemes().columns().count(), 2);
        // The raw tier keeps them, which is what makes it the primitive.
        assert_eq!("a\x1bb".sources().count(), 3);
        // ...and the faithful view (controls intact) is reachable after the fact.
        assert_eq!("a\x1bb".graphemes().columns().sources().count(), 3);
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
        assert_eq!(arena.get(glyphs[0]), Some(Cluster::from(FAMILY)));

        let glyphs: Vec<_> = FAMILY.graphemes().context(&mut arena).columns().collect();
        dbg!(glyphs);
    }

    #[test]
    fn lossy_restores_the_substituting_view() {
        let results = FAMILY.graphemes().lossy();
        assert_eq!(results.collect::<Vec<_>>(), [Grapheme::REPLACEMENT]);
    }

    #[test]
    fn size_hint_bounds_the_output() {
        assert_eq!(
            "abc"
                .graphemes()
                .context(&mut Arena::new())
                .lossy()
                .size_hint(),
            (3, Some(3))
        );
        assert_eq!(
            "abc"
                .graphemes()
                .context(&mut Arena::new())
                .columns()
                .size_hint(),
            (0, Some(3))
        );
        assert_eq!("a\x1bb".graphemes().collect::<Vec<_>>().len(), 3);
    }
    #[test]
    fn every_family_is_accepted_by_one_bound() {
        let vec = vec![b'a', b'b'];
        let small: SmallVec<char, 4> = SmallVec::from_buf(['a', 'b', 'c', 'd']);
        let owned = String::from("ab");
        let cow: Cow<'_, str> = Cow::Borrowed("abc");

        dbg!("ab".sources());
        // Text
        assert_eq!(count("ab"), 2);
        assert_eq!(count(owned.as_str()), 2);
        assert_eq!(count(cow.as_str()), 3);
        // A single source
        assert_eq!(count('x'), 1);
        assert_eq!(count(b'x'), 1);
        assert_eq!(count(Grapheme::SPACE), 1);
        // Containers
        assert_eq!(count(vec.as_slice()), 2);
        assert_eq!(count(['a', 'b', 'c']), 3);
        assert_eq!(count(AsSources(small.sources())), 4);
        assert_eq!(count(Some('a')), 1);
        assert_eq!(count(None::<char>), 0);
        assert_eq!(count(AsSources("ab".chars().rev())), 2);
        assert_eq!(count([("👍"), ("b")]), 2);
        // ...including a slice of non-`Copy` sources.
        assert_eq!(count("ab".graphemes().lossy()), 2);
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = "a👨\u{200D}👩中".sources().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn glyphs_needs_no_arena_for_scalars() {
        let glyphs: Vec<_> = "a中".graphemes().lossy().collect();
        assert_eq!(glyphs, [Grapheme::from('a'), Grapheme::from('中')]);
    }

    #[test]
    fn an_arena_can_be_added_after_the_fact() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = ("a👨\u{200D}👩中")
            .graphemes()
            .context(&mut arena)
            .lossy()
            .collect();

        assert_eq!(glyphs.len(), 3);
        assert!(glyphs[0].is_inline());
        assert!(glyphs[1].is_extended(), "a ZWJ sequence must intern");
        assert!(glyphs[2].is_inline());
        assert_eq!(arena.len(), 1, "and only that one reaches the arena");
    }

    #[test]
    fn the_lossy_door_substitutes_what_the_fallible_one_reports() {
        let lossy: Vec<_> = "e\u{0301}".graphemes().lossy().collect();
        assert_eq!(lossy, [Grapheme::REPLACEMENT]);

        let fallible: Vec<_> = "e\u{0301}".graphemes().collect();
        assert_eq!(fallible, [Err(crate::GraphemeError::RequiresContext)]);
    }
}
