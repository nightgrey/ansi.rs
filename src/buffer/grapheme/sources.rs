use std::borrow::Cow;
use std::iter;
use std::str::Chars;

use crate::{
    Clusters, Grapheme, GraphemeContextMut, GraphemeSource, Graphemes, Null, TryGraphemes,
};
/// A run of [`GraphemeSource`]s: text, a container of sources, or any iterator of them.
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
/// **Iterators** — any [`Iterator`] of sources, behind [`AnyGraphemeSources`].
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
/// # use kosmos::GraphemeSources;
/// // One glyph per cluster, not per scalar.
/// let glyphs: Vec<_> = "e\u{0301}!".graphemes().collect();
/// assert_eq!(glyphs.len(), 2);
/// ```
///
/// ```
/// # use kosmos::{Arena, Grapheme, GraphemeSources};
/// let mut arena = Arena::new();
/// let glyphs: Vec<_> = "e\u{0301}!".with_context(&mut arena).collect();
///
/// assert!(glyphs[0].is_extended());
/// assert_eq!(glyphs.len(), 2);
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a run of grapheme sources",
    label = "not a source run",
    note = "strings, `char`s and containers of sources already are; wrap an arbitrary iterator in `Sourced(iter)`"
)]
pub trait GraphemeSources: Sized {
    /// The iterator this type converts into.
    type IntoIter: Iterator<Item: GraphemeSource>;

    /// Convert `self` into an iterator of grapheme sources.
    fn grapheme_sources(self) -> Self::IntoIter;

    /// Encode `self` into glyphs, one per source, dropping control characters.
    ///
    /// This is the best-effort door: a cluster that needs an arena and has none
    /// is substituted with [`Glyph::REPLACEMENT`](crate::Grapheme::REPLACEMENT), so
    /// a row's columns stay aligned. Use [`try_glyphs`](Self::try_graphemes) to see
    /// the errors, or [`with_arena`](Self::with_context) to intern them.
    #[inline]
    fn graphemes(self) -> Graphemes<Self::IntoIter> {
        Graphemes::from_raw_parts(self.grapheme_sources(), Null)
    }
    #[inline]
    fn graphemes_with<Ctx: GraphemeContextMut>(self, ctx: Ctx) -> Graphemes<Self::IntoIter, Ctx> {
        Graphemes::from_raw_parts(self.grapheme_sources(), ctx)
    }

    /// [`glyphs`](Self::graphemes), with the errors surfaced.
    #[inline]
    fn try_graphemes(self) -> TryGraphemes<Self::IntoIter> {
        TryGraphemes::from_raw_parts(self.grapheme_sources(), Null)
    }
    #[inline]
    fn try_graphemes_with<Ctx: GraphemeContextMut>(
        self,
        ctx: Ctx,
    ) -> TryGraphemes<Self::IntoIter, Ctx> {
        TryGraphemes::from_raw_parts(self.grapheme_sources(), ctx)
    }
}

impl<'a> GraphemeSources for &'a str {
    type IntoIter = Clusters<'a>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        Clusters::new(self)
    }
}
impl<'a> GraphemeSources for &'a String {
    type IntoIter = Clusters<'a>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        Clusters::new(self)
    }
}
impl<'a> GraphemeSources for &'a Cow<'a, str> {
    type IntoIter = Clusters<'a>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        Clusters::new(self)
    }
}

macro_rules! sources_for_one {
    ($($ty:ty),* $(,)?) => {$(
        impl GraphemeSources for $ty {
            type IntoIter = std::iter::Once<Self>;

            #[inline]
            fn grapheme_sources(self) -> Self::IntoIter {
                std::iter::once(self)
            }
        }
    )*};
}

sources_for_one!(char, u8, crate::Grapheme);

impl<S: GraphemeSource> GraphemeSources for iter::Once<S> {
    type IntoIter = Self;
    fn grapheme_sources(self) -> Self::IntoIter {
        self
    }
}

impl<S: GraphemeSource> GraphemeSources for Vec<S> {
    type IntoIter = std::vec::IntoIter<S>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        self.into_iter()
    }
}
impl<'a, S: GraphemeSource> GraphemeSources for &'a Vec<S> {
    type IntoIter = std::slice::Iter<'a, S>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        self.iter()
    }
}
impl<S: GraphemeSource, const N: usize> GraphemeSources for [S; N] {
    type IntoIter = std::array::IntoIter<S, N>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        self.into_iter()
    }
}
impl<'a, S: GraphemeSource> GraphemeSources for &'a [S] {
    type IntoIter = std::slice::Iter<'a, S>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        self.iter()
    }
}
impl GraphemeSources for Chars<'_> {
    type IntoIter = Self;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        self
    }
}
impl GraphemeSources for Clusters<'_> {
    type IntoIter = Self;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        self
    }
}
impl<S: GraphemeSource> GraphemeSources for Option<S> {
    type IntoIter = std::option::IntoIter<S>;

    #[inline]
    fn grapheme_sources(self) -> Self::IntoIter {
        self.into_iter()
    }
}
/// An adapter for wrapping any iterator as a source of [`GraphemeSource`]s.
/// ```
/// # use kosmos::{GraphemeSources, AnyGraphemeSources};
/// let count = AnyGraphemeSources("hello".chars().rev()).graphemes().count();
/// assert_eq!(count, 5);
/// ```
///
/// Because it is a tuple struct with a public field, no helper function is
/// needed — construct it directly at the call site.
///
/// # Examples
///
/// ```
/// # use kosmos::{GraphemeSources, AnyGraphemeSources};
/// // Any iterator whose items are sources:
/// let it = vec!['h', 'é', 'l', 'l', 'o']
///     .into_iter()
///     .filter(|c| *c != 'l');
/// assert_eq!(AnyGraphemeSources(it).graphemes().count(), 3);
/// ```
pub struct AnyGraphemeSources<I>(pub I);

impl<I: Iterator<Item: GraphemeSource>> GraphemeSources for AnyGraphemeSources<I> {
    type IntoIter = I;

    fn grapheme_sources(self) -> I {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Grapheme};
    use smallvec::SmallVec;

    /// Every family, exercised through one generic bound. The container impls
    /// used to recurse until the stack gave out (the `grapheme_sources` naming), so
    /// merely *calling* each one is the regression guard.
    fn count(sources: impl GraphemeSources) -> usize {
        sources.grapheme_sources().count()
    }

    #[test]
    fn every_family_is_accepted_by_one_bound() {
        let vec = vec![b'a', b'b'];
        let small: SmallVec<char, 4> = SmallVec::from_buf(['a', 'b', 'c', 'd']);
        let owned = String::from("ab");
        let cow: Cow<'_, str> = Cow::Borrowed("abc");

        dbg!("ab".grapheme_sources());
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
        assert_eq!(count(AnyGraphemeSources(small.grapheme_sources())), 4);
        assert_eq!(count(Some('a')), 1);
        assert_eq!(count(None::<char>), 0);
        assert_eq!(count(AnyGraphemeSources("ab".chars().rev())), 2);
        assert_eq!(count(vec![String::from("👍"), String::from("b")]), 2);
        // ...including a slice of non-`Copy` sources.
        let owned: Vec<String> = vec![String::from("ab"), String::from("cd")];
        assert_eq!(count(owned.as_slice()), 2);
        // ...and a Glyphs, which is just an iterator of handles.
        assert_eq!(
            count(Graphemes::from_raw_parts("ab".grapheme_sources(), Null)),
            2
        );
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = "a👨\u{200D}👩中".grapheme_sources().collect();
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
        let glyphs: Vec<_> = "a👨\u{200D}👩中".graphemes_with(&mut arena).collect();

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

        let fallible: Vec<_> = "e\u{0301}".try_graphemes().collect();
        assert_eq!(fallible, [Err(crate::GraphemeError::RequiresContext)]);
    }
}
