use crate::{
    Clusters, Columns, Contextual, Grapheme, GraphemeContextMut, GraphemeError, Loose, Source,
    Strict,
};
use derive_more::{Deref, DerefMut};
use std::iter;
use std::str::Chars;

/// A run of [`Source`]s: text, a container of sources, or any iterator of them.
pub trait IntoSources: Sized {
    /// The iterator this type converts into.
    type IntoSources: Iterator<Item: Source>;
    fn into_sources(self) -> Self::IntoSources;

    #[inline]
    fn try_graphemes(self) -> Strict<Self::IntoSources> {
        self.strict()
    }
    
    #[inline]
    fn graphemes(self) -> Loose<Self::IntoSources> {
        self.loose()
    }
    
    #[inline]
    fn strict(self) -> Strict<Self::IntoSources> {
        Strict(self.into_sources())
    }
    
    #[inline]
    fn loose(self) -> Loose<Self::IntoSources> {
        Loose(self.into_sources())
    }
    
    #[inline]
    fn context<C: GraphemeContextMut>(self, context: C) -> Contextual<Self::IntoSources, C> {
        Contextual(self.into_sources(), context)
    }
    
    #[inline]
    fn columns(self) -> Columns<Self::IntoSources> {
        Columns::new(self.into_sources())
    }
}

impl<S: Source> IntoSources for iter::Once<S> {
    type IntoSources = Self;
    
    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}
impl<S: Source> IntoSources for Option<S> {
    type IntoSources = std::option::IntoIter<S>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<'a, S: Source> IntoSources for &'a Vec<S> {
    type IntoSources = std::slice::Iter<'a, S>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<'a, S: Source> IntoSources for &'a [S] {
    type IntoSources = std::slice::Iter<'a, S>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<S: Source, const N: usize> IntoSources for [S; N] {
    type IntoSources = std::array::IntoIter<S, N>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}

impl IntoSources for char {
    type IntoSources = std::iter::Once<Self>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        std::iter::once(self)
    }
}
impl IntoSources for u8 {
    type IntoSources = std::iter::Once<Self>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        std::iter::once(self)
    }
}
impl IntoSources for Grapheme {
    type IntoSources = std::iter::Once<Self>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        std::iter::once(self)
    }
}

impl<'a> IntoSources for &'a str {
    type IntoSources = Clusters<'a>;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        Clusters::new(self)
    }
}

impl<'a> IntoSources for Chars<'a> {
    type IntoSources = Self;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

impl<'a> IntoSources for unicode_segmentation::Graphemes<'a> {
    type IntoSources = Self;

    #[inline]
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

/// An iterator of sources
pub trait Sources: Iterator<Item: Source> + Sized {
    fn columns(self) -> Columns<Self> {
        Columns::new(self)
    }

    #[inline]
    fn context<C: GraphemeContextMut>(self, context: C) -> Contextual<Self, C> {
        Contextual(self, context)
    }

    #[inline]
    fn try_graphemes(self) -> Strict<Self> {
        Strict(self)
    }

    #[inline]
    fn graphemes(self) -> Loose<Self> {
        Loose(self)
    }
}

/// An adapter for wrapping any iterator as a source of [`Source`]s.
/// ```
/// # use kosmos::{IntoSources, AnySources};
/// let count = AnySources("hello".chars().rev()).graphemes().count();
/// assert_eq!(count, 5);
/// ```
#[derive(Debug, Clone, Deref, DerefMut)]
pub struct AnySources<I>(pub I);

pub fn sources<I: Iterator<Item: Source>>(
    iter: impl IntoSources<IntoSources = I>,
) -> AnySources<I> {
    AnySources(iter.into_sources())
}

impl<I: Iterator<Item: Source>> IntoSources for AnySources<I> {
    type IntoSources = I;

    #[inline]
    fn into_sources(self) -> I {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{AnySources, IntoSources};
    use crate::{Arena, Grapheme, Loose};
    use smallvec::SmallVec;
    use std::borrow::Cow;

    /// Every family, exercised through one generic bound. The container impls
    /// used to recurse until the stack gave out (the `sources` naming), so
    /// merely *calling* each one is the regression guard.
    fn count(sources: impl IntoSources) -> usize {
        sources.into_sources().count()
    }

    #[test]
    fn every_family_is_accepted_by_one_bound() {
        let vec = vec![b'a', b'b'];
        let small: SmallVec<char, 4> = SmallVec::from_buf(['a', 'b', 'c', 'd']);
        let owned = String::from("ab");
        let cow: Cow<'_, str> = Cow::Borrowed("abc");

        dbg!("ab".into_sources());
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
        assert_eq!(count(AnySources(small.into_sources())), 4);
        assert_eq!(count(Some('a')), 1);
        assert_eq!(count(None::<char>), 0);
        assert_eq!(count(AnySources("ab".chars().rev())), 2);
        assert_eq!(count([("👍"), ("b")]), 2);
        // ...including a slice of non-`Copy` sources.
        assert_eq!(count(Loose("ab".into_sources())), 2);
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = "a👨\u{200D}👩中".into_sources().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn glyphs_needs_no_arena_for_scalars() {
        let glyphs: Vec<_> = "a中".into_sources().graphemes().collect();
        assert_eq!(glyphs, [Grapheme::from('a'), Grapheme::from('中')]);
    }

    #[test]
    fn an_arena_can_be_added_after_the_fact() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = ("a👨\u{200D}👩中").into_sources().graphemes().collect();

        assert_eq!(glyphs.len(), 3);
        assert!(glyphs[0].is_inline());
        assert!(glyphs[1].is_extended(), "a ZWJ sequence must intern");
        assert!(glyphs[2].is_inline());
        assert_eq!(arena.len(), 1, "and only that one reaches the arena");
    }

    #[test]
    fn the_lossy_door_substitutes_what_the_fallible_one_reports() {
        let lossy: Vec<_> = "e\u{0301}".into_sources().graphemes().collect();
        assert_eq!(lossy, [Grapheme::REPLACEMENT]);

        let fallible: Vec<_> = "e\u{0301}"
            .into_sources()
            .graphemes()
            .try_graphemes()
            .collect();
        assert_eq!(fallible, [Err(crate::GraphemeError::RequiresContext)]);
    }
}
