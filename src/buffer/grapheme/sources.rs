use crate::{Clusters, Grapheme, GraphemeContextMut, Graphemes, Null, Source};
use std::borrow::Cow;
use std::iter;
use std::str::Chars;
/// A run of [`Source`]s: text, a container of sources, or any iterator of them.
///
/// This is the crate's unified input type. Anything that implements it can be
/// written into a [`Buffer`](crate::Buffer) or a paint surface, and functions
/// that accept text should take `impl Sources` rather than a concrete type.
///
/// # What implements it
///
/// **Text** — borrowed strings segment into one source per extended grapheme
/// cluster, borrowing from the input with no allocation:
///
/// - `&str`, `&String`, `&Cow<str>`
///
/// **A single source** — wrapped in [`std::iter::once`]:
///
/// - [`char`], [`u8`], [`Glyph`](crate::Grapheme)
///
/// **Containers** — one source per element:
///
/// - `Vec<S>`, `[S; N]`, `Option<S>`, `&Vec<S>`, `&[S]` where `S: Source`
///
/// **Iterators** — any [`Iterator`] of sources, behind [`Sources`].
///
/// # The three doors
///
/// | You want | Call |
/// |---|---|
/// | glyphs, best-effort | [`glyphs`](Self::graphemes) |
/// | glyphs, with an arena | [`with_arena`](Self::with_context) |
/// | glyphs or errors | [`try_glyphs`](Self::try_graphemes) |
///
/// # Examples
///
/// ```
/// # use kosmos::IntoSources;
/// // One glyph per cluster, not per scalar.
/// let glyphs: Vec<_> = "e\u{0301}!".graphemes().collect();
/// assert_eq!(glyphs.len(), 2);
/// ```
///
/// ```
/// # use kosmos::{Arena, Grapheme, IntoSources};
/// let mut arena = Arena::new();
/// let glyphs: Vec<_> = "e\u{0301}!".graphemes().with(&mut arena).collect();
///
/// assert!(glyphs[0].is_extended());
/// assert_eq!(glyphs.len(), 2);
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a run of grapheme sources",
    label = "not a source run",
    note = "strings, `char`s and containers of sources already are; wrap an arbitrary iterator in `Sourced(iter)`"
)]
pub trait IntoSources: Sized {
    /// The iterator this type converts into.
    type IntoSources: Iterator<Item: Source>;

    fn sources(self) -> Self::IntoSources;

    /// One handle per source. Refine with [`.with(ctx)`](Graphemes::with)
    /// and [`.lossy()`](Graphemes::lossy).
    #[inline]
    fn graphemes(self) -> Graphemes<Self::IntoSources> {
        Graphemes::from_raw_parts(self.sources(), Null)
    }
}

impl<'a> IntoSources for &'a str {
    type IntoSources = Clusters<'a>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        Clusters::new(self)
    }
}
impl<'a> IntoSources for &'a String {
    type IntoSources = Clusters<'a>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        Clusters::new(self)
    }
}
impl<'a> IntoSources for &'a Cow<'a, str> {
    type IntoSources = Clusters<'a>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        Clusters::new(self)
    }
}

macro_rules! sources_for_one {
    ($($ty:ty),* $(,)?) => {$(
        impl IntoSources for $ty {
            type IntoSources = std::iter::Once<Self>;

            #[inline]
            fn sources(self) -> Self::IntoSources {
                std::iter::once(self)
            }
        }
    )*};
}

sources_for_one!(char, u8, crate::Grapheme);

impl<S: Source> IntoSources for iter::Once<S> {
    type IntoSources = Self;
    fn sources(self) -> Self::IntoSources {
        self
    }
}

impl<S: Source> IntoSources for Vec<S> {
    type IntoSources = std::vec::IntoIter<S>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<'a, S: Source> IntoSources for &'a Vec<S> {
    type IntoSources = std::slice::Iter<'a, S>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        self.iter()
    }
}
impl<S: Source, const N: usize> IntoSources for [S; N] {
    type IntoSources = std::array::IntoIter<S, N>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
impl<'a, S: Source> IntoSources for &'a [S] {
    type IntoSources = std::slice::Iter<'a, S>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        self.iter()
    }
}
impl IntoSources for Chars<'_> {
    type IntoSources = Self;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        self
    }
}
impl IntoSources for Clusters<'_> {
    type IntoSources = Self;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        self
    }
}
impl<S: Source> IntoSources for Option<S> {
    type IntoSources = std::option::IntoIter<S>;

    #[inline]
    fn sources(self) -> Self::IntoSources {
        self.into_iter()
    }
}
/// An adapter for wrapping any iterator as a source of [`Source`]s.
/// ```
/// # use kosmos::{IntoSources, Sources};
/// let count = Sources("hello".chars().rev()).graphemes().count();
/// assert_eq!(count, 5);
/// ```
///
/// Because it is a tuple struct with a public field, no helper function is
/// needed — construct it directly at the call site.
///
/// # Examples
///
/// ```
/// # use kosmos::{IntoSources, Sources};
/// // Any iterator whose items are sources:
/// let it = vec!['h', 'é', 'l', 'l', 'o']
///     .into_iter()
///     .filter(|c| *c != 'l');
/// assert_eq!(Sources(it).graphemes().count(), 3);
/// ```
pub struct Sources<I>(pub I);

impl<I: Iterator<Item: Source>> IntoSources for Sources<I> {
    type IntoSources = I;

    fn sources(self) -> I {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Grapheme};
    use smallvec::SmallVec;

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
        assert_eq!(count(&owned), 2);
        assert_eq!(count(&cow), 3);
        // A single source
        assert_eq!(count('x'), 1);
        assert_eq!(count(b'x'), 1);
        assert_eq!(count(Grapheme::SPACE), 1);
        // Containers
        assert_eq!(count(vec.clone()), 2);
        assert_eq!(count(vec.as_slice()), 2);
        assert_eq!(count(['a', 'b', 'c']), 3);
        assert_eq!(count(Sources(small.sources())), 4);
        assert_eq!(count(Some('a')), 1);
        assert_eq!(count(None::<char>), 0);
        assert_eq!(count(Sources("ab".chars().rev())), 2);
        assert_eq!(count(vec![String::from("👍"), String::from("b")]), 2);
        // ...including a slice of non-`Copy` sources.
        let owned: Vec<String> = vec![String::from("ab"), String::from("cd")];
        assert_eq!(count(owned.as_slice()), 2);
        // ...and a Glyphs, which is just an iterator of handles.
        assert_eq!(count(Graphemes::from_raw_parts("ab".sources(), Null)), 2);
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = "a👨\u{200D}👩中".sources().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn glyphs_needs_no_arena_for_scalars() {
        let glyphs: Vec<_> = "a中".graphemes().collect();
        assert_eq!(glyphs, [Grapheme::from('a'), Grapheme::from('中')]);
    }

    #[test]
    fn an_arena_can_be_added_after_the_fact() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = "a👨\u{200D}👩中".graphemes().with(&mut arena).collect();

        assert_eq!(glyphs.len(), 3);
        assert!(glyphs[0].is_inline());
        assert!(glyphs[1].is_extended(), "a ZWJ sequence must intern");
        assert!(glyphs[2].is_inline());
        assert_eq!(arena.len(), 1, "and only that one reaches the arena");
    }

    #[test]
    fn the_lossy_door_substitutes_what_the_fallible_one_reports() {
        let lossy: Vec<_> = "e\u{0301}".graphemes().collect();
        assert_eq!(lossy, [Grapheme::REPLACEMENT]);

        let fallible: Vec<_> = "e\u{0301}".graphemes().strict().collect();
        assert_eq!(fallible, [Err(crate::GraphemeError::RequiresContext)]);
    }
}
