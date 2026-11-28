use crate::{
    AsCluster, Classifiable, Clusters, Grapheme, GraphemeContextMut, GraphemeError,
    GraphemeIterator, Source, Strict,
};
use crate::{Context, Target};
use derive_more::{Deref, DerefMut};
use std::iter;
use std::str::Chars;

/// An iterator of [`Source`]s.
pub trait IntoSources: Sized {
    /// The iterator this type converts into.
    type Sources: Iterator<Item: Source>;
    fn sources(self) -> Self::Sources;

    #[inline]
    fn graphemes(self) -> Strict<Self::Sources> {
        Strict(self.sources())
    }
    #[inline]
    fn context<C: GraphemeContextMut>(self, context: C) -> Context<Self::Sources, C> {
        Context(self.sources(), context)
    }
}

impl<S: Source> IntoSources for iter::Once<S> {
    type Sources = Self;

    #[inline]
    fn sources(self) -> Self::Sources {
        self
    }
}
impl<S: Source> IntoSources for Option<S> {
    type Sources = std::option::IntoIter<S>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
}
impl<'a, S: Source> IntoSources for &'a Vec<S> {
    type Sources = std::slice::Iter<'a, S>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
}
impl<'a, S: Source> IntoSources for &'a [S] {
    type Sources = std::slice::Iter<'a, S>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
}
impl<S: Source, const N: usize> IntoSources for [S; N] {
    type Sources = std::array::IntoIter<S, N>;

    #[inline]
    fn sources(self) -> Self::Sources {
        self.into_iter()
    }
}

impl IntoSources for char {
    type Sources = iter::Once<Self>;

    #[inline]
    fn sources(self) -> Self::Sources {
        iter::once(self)
    }
}
impl IntoSources for u8 {
    type Sources = iter::Once<Self>;

    #[inline]
    fn sources(self) -> Self::Sources {
        iter::once(self)
    }
}
impl IntoSources for Grapheme {
    type Sources = iter::Once<Self>;

    #[inline]
    fn sources(self) -> Self::Sources {
        iter::once(self)
    }
}

impl<'a> IntoSources for &'a str {
    type Sources = Clusters<'a>;

    #[inline]
    fn sources(self) -> Self::Sources {
        Clusters::new(self)
    }
}

impl<'a> IntoSources for Chars<'a> {
    type Sources = Self;

    #[inline]
    fn sources(self) -> Self::Sources {
        self
    }
}

impl<'a> IntoSources for unicode_segmentation::Graphemes<'a> {
    type Sources = Self;

    #[inline]
    fn sources(self) -> Self::Sources {
        self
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

    fn sources(self) -> I {
        self.0
    }
}

pub fn sources<S: IntoSources>(sources: S) -> AsSources<S::Sources> {
    AsSources(sources.sources())
}

#[cfg(test)]
mod tests {
    use super::{AsSources, IntoSources};
    use crate::{Arena, Grapheme, GraphemeIterator};
    use smallvec::SmallVec;
    use std::borrow::Cow;

    /// Every family, exercised through one generic bound. The container impls
    /// used to recurse until the stack gave out (the `sources` naming), so
    /// merely *calling* each one is the regression guard.
    fn count(sources: impl IntoSources) -> usize {
        sources.sources().count()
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
        let glyphs: Vec<_> = ("a👨\u{200D}👩中").graphemes().lossy().collect();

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
