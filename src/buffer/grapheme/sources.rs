use std::borrow::Cow;
use std::iter;
use std::str::Chars;

use crate::{
    Columns, Grapheme, GraphemeContextMut, GraphemeSource, Graphemes, Null, TerminalSources,
    TryGraphemes,
};

/// An adapter for wrapping any iterator as a source of [`GraphemeSource`]s.
///
/// [`GraphemeSources`] is deliberately implemented for a fixed set of common containers
/// rather than blanket-implemented for every [`IntoIterator`] — a blanket impl
/// cannot coexist with the text impls (`&str` is not `IntoIterator` *today*,
/// but coherence must assume it might become one), so iterators get an explicit
/// door instead. If you have an arbitrary iterator — filtered, reversed, mapped,
/// chained — wrap it in [`Sourced`]:
///
/// ```
/// # use kosmos::{GraphemeSources, Sourced};
/// let count = Sourced("hello".chars().rev()).graphemes().count();
/// assert_eq!(count, 5);
/// ```
///
/// Because it is a tuple struct with a public field, no helper function is
/// needed — construct it directly at the call site.
///
/// # Examples
///
/// ```
/// # use kosmos::{GraphemeSources, Sourced};
/// // Any iterator whose items are sources:
/// let it = vec!['h', 'é', 'l', 'l', 'o']
///     .into_iter()
///     .filter(|c| *c != 'l');
/// assert_eq!(Sourced(it).graphemes().count(), 3);
/// ```
pub struct Sourced<I>(pub I);

impl<I: Iterator<Item: GraphemeSource>> GraphemeSources for Sourced<I> {
    type IntoIter = I;

    fn into_sources(self) -> I {
        self.0
    }
}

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
/// **Iterators** — any [`Iterator`] of sources, behind [`Sourced`].
///
/// # The three doors
///
/// | You want | Call |
/// |---|---|
/// | glyphs, best-effort | [`glyphs`](Self::graphemes) |
/// | glyphs, with an arena | [`with_arena`](Self::with_arena) |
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
/// let glyphs: Vec<_> = "e\u{0301}!".with_arena(&mut arena).collect();
///
/// assert!(glyphs[0].is_stored());
/// assert_eq!(glyphs.len(), 2);
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a run of grapheme sources",
    label = "not a source run",
    note = "strings, `char`s and containers of sources already are; wrap an arbitrary iterator in `Sourced(iter)`"
)]
pub trait GraphemeSources {
    /// The iterator this type converts into.
    ///
    /// Each implementation picks the most efficient iterator available —
    /// [`TerminalSources`] for borrowed text, [`std::vec::IntoIter`] for owned vectors,
    /// [`std::slice::Iter`] for borrowed slices — so encoding never costs more
    /// than the input already requires.
    type IntoIter: Iterator<Item: GraphemeSource>;

    /// Convert `self` into an iterator of sources.
    ///
    /// This is the low-level primitive and the **faithful** tier: it filters
    /// nothing, so control characters come through. Usually you want
    /// [`glyphs`](Self::graphemes), which drops them.
    fn into_sources(self) -> Self::IntoIter;

    /// Encode `self` into glyphs, one per source, dropping control characters.
    ///
    /// This is the best-effort door: a cluster that needs an arena and has none
    /// is substituted with [`Glyph::REPLACEMENT`](crate::Grapheme::REPLACEMENT), so
    /// a row's columns stay aligned. Use [`try_glyphs`](Self::try_graphemes) to see
    /// the errors, or [`with_arena`](Self::with_arena) to intern them.
    #[inline]
    fn graphemes(self) -> Graphemes<Self::IntoIter>
    where
        Self: Sized,
    {
        Graphemes::from_raw_parts(self.into_sources(), Null)
    }

    /// [`glyphs`](Self::graphemes), with the errors surfaced.
    #[inline]
    fn try_graphemes(self) -> TryGraphemes<Self::IntoIter>
    where
        Self: Sized,
    {
        self.graphemes().fallible()
    }

    /// Returns an iterator over the columns.
    fn columns(self) -> Columns<impl Iterator<Item = Grapheme>>
    where
        Self: Sized,
    {
        Columns::new(self.graphemes())
    }

    /// Encode `self` into glyphs, interning what needs an arena.
    ///
    /// `arena` is taken by value, so `&mut arena` works (a `&mut C` is itself an
    /// [`GraphemeContextMut`]) and the borrow lives exactly as long as the iterator does.
    ///
    /// ```
    /// # use kosmos::{Arena, GraphemeSources};
    /// let mut arena = Arena::new();
    /// for glyph in "👨\u{200D}👩".with_arena(&mut arena) {
    ///     assert!(glyph.is_stored());
    /// }
    /// ```
    #[inline]
    fn with_arena<A: GraphemeContextMut>(self, arena: A) -> Graphemes<Self::IntoIter, A>
    where
        Self: Sized,
    {
        Graphemes::from_raw_parts(self.into_sources(), arena)
    }
}

impl<'a> GraphemeSources for &'a str {
    type IntoIter = TerminalSources<'a>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        TerminalSources::new(self)
    }
}
impl<'a> GraphemeSources for &'a String {
    type IntoIter = TerminalSources<'a>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        TerminalSources::new(self)
    }
}
impl<'a> GraphemeSources for &'a Cow<'a, str> {
    type IntoIter = TerminalSources<'a>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        TerminalSources::new(self)
    }
}

macro_rules! sources_for_one {
    ($($ty:ty),* $(,)?) => {$(
        impl GraphemeSources for $ty {
            type IntoIter = std::iter::Once<Self>;

            #[inline]
            fn into_sources(self) -> Self::IntoIter {
                std::iter::once(self)
            }
        }
    )*};
}

sources_for_one!(char, u8, crate::Grapheme);

impl<S: GraphemeSource> GraphemeSources for iter::Once<S> {
    type IntoIter = Self;
    fn into_sources(self) -> Self::IntoIter {
        self
    }
}

impl<S: GraphemeSource> GraphemeSources for Vec<S> {
    type IntoIter = std::vec::IntoIter<S>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        self.into_iter()
    }
}
impl<'a, S: GraphemeSource> GraphemeSources for &'a Vec<S> {
    type IntoIter = std::slice::Iter<'a, S>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        self.iter()
    }
}
impl<S: GraphemeSource, const N: usize> GraphemeSources for [S; N] {
    type IntoIter = std::array::IntoIter<S, N>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        self.into_iter()
    }
}
impl<S: GraphemeSource> GraphemeSources for Option<S> {
    type IntoIter = std::option::IntoIter<S>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        self.into_iter()
    }
}
impl<'a, S: GraphemeSource> GraphemeSources for &'a [S] {
    type IntoIter = std::slice::Iter<'a, S>;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        self.iter()
    }
}
impl GraphemeSources for Chars<'_> {
    type IntoIter = Self;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        self
    }
}
impl GraphemeSources for TerminalSources<'_> {
    type IntoIter = Self;

    #[inline]
    fn into_sources(self) -> Self::IntoIter {
        self
    }
}

#[cfg(test)]
mod tests {
    use smallvec::SmallVec;

    use super::*;
    use crate::{Arena, Grapheme};

    /// Every family, exercised through one generic bound. The container impls
    /// used to recurse until the stack gave out (the `into_sources` naming), so
    /// merely *calling* each one is the regression guard.
    fn count(sources: impl GraphemeSources) -> usize {
        sources.into_sources().count()
    }

    #[test]
    fn every_family_is_accepted_by_one_bound() {
        let vec = vec![b'a', b'b'];
        let small: SmallVec<char, 4> = SmallVec::from_buf(['a', 'b', 'c', 'd']);
        let owned = String::from("ab");
        let cow: Cow<'_, str> = Cow::Borrowed("abc");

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
        assert_eq!(count(Sourced(small.into_sources())), 4);
        assert_eq!(count(Some('a')), 1);
        assert_eq!(count(None::<char>), 0);
        assert_eq!(count(Sourced("ab".chars().rev())), 2);
        assert_eq!(count(vec![String::from("👍"), String::from("b")]), 2);
        // ...including a slice of non-`Copy` sources.
        let owned: Vec<String> = vec![String::from("ab"), String::from("cd")];
        assert_eq!(count(owned.as_slice()), 2);
        // ...and a Glyphs, which is just an iterator of handles.
        assert_eq!(
            count(Graphemes::from_raw_parts("ab".into_sources(), Null)),
            2
        );
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = "a👨\u{200D}👩中".into_sources().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn glyphs_needs_no_arena_for_scalars() {
        let glyphs: Vec<_> = "a中".graphemes().collect();
        assert_eq!(
            glyphs,
            [Grapheme::from_char('a'), Grapheme::from_char('中')]
        );
    }

    #[test]
    fn an_arena_can_be_added_after_the_fact() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = "a👨\u{200D}👩中".with_arena(&mut arena).collect();

        assert_eq!(glyphs.len(), 3);
        assert!(glyphs[0].is_scalar());
        assert!(glyphs[1].is_stored(), "a ZWJ sequence must intern");
        assert!(glyphs[2].is_scalar());
        assert_eq!(arena.len(), 1, "and only that one reaches the arena");
    }

    #[test]
    fn the_lossy_door_substitutes_what_the_fallible_one_reports() {
        let lossy: Vec<_> = "e\u{0301}".graphemes().collect();
        assert_eq!(lossy, [Grapheme::REPLACEMENT]);

        let fallible: Vec<_> = "e\u{0301}".try_graphemes().collect();
        assert_eq!(fallible, [Err(crate::GraphemeError::NeedsArena)]);
    }
}
