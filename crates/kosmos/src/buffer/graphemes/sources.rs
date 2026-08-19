use crate::{Grapheme, GraphemeContextMut, GraphemeError, Source};
use smallvec::SmallVec;
use std::borrow::Cow;
use std::{iter, option, slice};
use unicode_segmentation::UnicodeSegmentation;

/// Zero or more [`Source`]s.
///
/// # Two source tiers, and where controls are dropped
///
/// A control character must never become a cell: a raw `\x1b` in user text is
/// input to be ignored, not a glyph. Both tiers therefore drop controls, but
/// they check for them at *different* points, because the cheap test differs:
///
/// - [`sources`](Self::sources) filters at the **source** level, which costs one
///   [`Source::class`] call per item. It is for callers that want the text back.
/// - [`inlined`](Self::inlined) / [`interned`](Self::interned) filter the minted
///   **handle**, where control-ness is a tag bit already paid for by the mint.
///   That is the render path, so it is the one that must not classify twice.
///
/// [`into_sources`](Self::into_sources) is the raw primitive and filters nothing.
pub trait Sources {
    type Item: Source;
    type Iter: Iterator<Item = Self::Item>;

    /// Every source, verbatim — controls included.
    ///
    /// # Why not `iter`
    ///
    /// This method takes `self` **by value**, while every container it is
    /// implemented for has an inherent `iter` taking `&self`. For a receiver
    /// like `&Vec<S>` the by-value trait method is therefore the *better*
    /// match, so an `iter()` here would resolve back to itself: `&Vec<S>`,
    /// `&SmallVec<S, N>` and `&Cow<[S]>` each recursed until the stack died.
    /// Nothing shadows `into_sources`.
    fn into_sources(self) -> Self::Iter;

    /// Every source that can occupy a cell — controls dropped.
    fn sources(self) -> impl Iterator<Item = Self::Item>
    where
        Self: Sized,
    {
        self.into_sources().filter(|source| !source.is_control())
    }

    /// A handle per source, without a context — a cluster that needs an arena
    /// comes back as [`GraphemeError::AllocationRequested`].
    fn inlined(self) -> impl Iterator<Item = Result<Grapheme, GraphemeError>>
    where
        Self: Sized,
    {
        drop_controls(self.into_sources().map(Grapheme::try_new))
    }

    /// A handle per source, interning into `ctx` whatever cannot be inlined.
    fn interned<C: GraphemeContextMut>(
        self,
        ctx: &mut C,
    ) -> impl Iterator<Item = Result<Grapheme, GraphemeError>>
    where
        Self: Sized,
    {
        drop_controls(
            self.into_sources()
                .map(|source| Grapheme::try_extended(source, ctx)),
        )
    }
}

/// Drop minted control handles — a tag-bit test, so the mint's own
/// classification is the only one paid for. Errors pass through untouched.
#[inline]
fn drop_controls(
    handles: impl Iterator<Item = Result<Grapheme, GraphemeError>>,
) -> impl Iterator<Item = Result<Grapheme, GraphemeError>> {
    handles.filter(|handle| !matches!(handle, Ok(g) if g.is_control()))
}

impl Sources for char {
    type Item = char;
    type Iter = iter::Once<char>;
    fn into_sources(self) -> Self::Iter {
        iter::once(self)
    }
}

impl Sources for Grapheme {
    type Item = Grapheme;
    type Iter = iter::Once<Grapheme>;
    fn into_sources(self) -> Self::Iter {
        iter::once(self)
    }
}

impl<'a> Sources for &'a str {
    type Item = &'a str;
    type Iter = Clusters<'a>;
    fn into_sources(self) -> Self::Iter {
        Clusters::new(self)
    }
}

impl<'a> Sources for &'a String {
    type Item = &'a str;
    type Iter = Clusters<'a>;
    fn into_sources(self) -> Self::Iter {
        Clusters::new(self)
    }
}

/// A string's grapheme clusters, with a fast path for text that has none.
///
/// # Why this isn't just [`UnicodeSegmentation::graphemes`]
///
/// UAX #29 segmentation costs about 10ns per byte, which made it **82% of the
/// whole text→cells stage**: segmenting a 130-column ASCII row took 1.3µs while
/// classifying every character in it took 56ns. A terminal's text is
/// overwhelmingly ASCII, and in ASCII the cluster boundaries are already known —
/// every byte is its own cluster.
///
/// The one exception is why this checks for `\r` rather than only for ASCII:
/// GB3 makes CRLF a *single* cluster, so `"\r\n"` is the one ASCII string whose
/// segmentation is not one-byte-per-cluster. Rather than special-case it in the
/// hot loop, its presence sends the whole string down the general path — it is
/// vanishingly rare in text being drawn into cells, and the check is one
/// `memchr` pass over bytes already in cache from the ASCII scan.
#[derive(Clone, Debug)]
pub enum Clusters<'a> {
    /// Each byte is one cluster; `front..back` is what's left to yield.
    Ascii {
        text: &'a str,
        front: usize,
        back: usize,
    },
    /// Full UAX #29 segmentation — `graphemes(true)`, matching terminals.
    Segmented(unicode_segmentation::Graphemes<'a>),
}

impl<'a> Clusters<'a> {
    #[inline]
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        if text.is_ascii() && memchr::memchr(b'\r', text.as_bytes()).is_none() {
            Self::Ascii {
                text,
                front: 0,
                back: text.len(),
            }
        } else {
            Self::Segmented(text.graphemes(true))
        }
    }

    /// One byte of all-ASCII text as a `str`.
    ///
    /// # Safety
    ///
    /// `at` must be `< text.len()`, and `text` must be all-ASCII — every byte
    /// offset is then a char boundary, so the one-byte range is a whole `str`.
    /// Skipping the boundary check `get` would do is the point of the fast path.
    #[inline]
    unsafe fn byte_at(text: &'a str, at: usize) -> &'a str {
        debug_assert!(text.is_ascii() && at < text.len());
        unsafe { text.get_unchecked(at..at + 1) }
    }
}

impl<'a> Iterator for Clusters<'a> {
    type Item = &'a str;

    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        match self {
            Self::Ascii { text, front, back } => {
                if front >= back {
                    return None;
                }
                let at = *front;
                *front += 1;
                Some(unsafe { Self::byte_at(text, at) })
            }
            Self::Segmented(graphemes) => graphemes.next(),
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            // Exact: one cluster per remaining byte.
            Self::Ascii { front, back, .. } => {
                let remaining = back.saturating_sub(*front);
                (remaining, Some(remaining))
            }
            Self::Segmented(graphemes) => graphemes.size_hint(),
        }
    }
}

impl<'a> DoubleEndedIterator for Clusters<'a> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a str> {
        match self {
            Self::Ascii { text, front, back } => {
                if front >= back {
                    return None;
                }
                *back -= 1;
                Some(unsafe { Self::byte_at(text, *back) })
            }
            Self::Segmented(graphemes) => graphemes.next_back(),
        }
    }
}

impl std::iter::FusedIterator for Clusters<'_> {}

impl<'a, S: Source> Sources for &'a [S] {
    type Item = &'a S;
    type Iter = slice::Iter<'a, S>;
    fn into_sources(self) -> Self::Iter {
        <[S]>::iter(self)
    }
}

impl<S: Source, const N: usize> Sources for [S; N] {
    type Item = S;
    type Iter = std::array::IntoIter<S, N>;
    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}

impl<S: Source> Sources for Vec<S> {
    type Item = S;
    type Iter = std::vec::IntoIter<S>;
    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}

impl<'a, S: Source> Sources for &'a Vec<S> {
    type Item = &'a S;
    type Iter = slice::Iter<'a, S>;
    fn into_sources(self) -> Self::Iter {
        <[S]>::iter(self)
    }
}

impl<S: Source, const N: usize> Sources for SmallVec<S, N> {
    type Item = S;
    type Iter = smallvec::IntoIter<S, N>;
    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}

impl<'a, S: Source, const N: usize> Sources for &'a SmallVec<S, N> {
    type Item = &'a S;
    type Iter = slice::Iter<'a, S>;
    fn into_sources(self) -> Self::Iter {
        <[S]>::iter(self)
    }
}

impl<S: Source> Sources for Option<S> {
    type Item = S;
    type Iter = option::IntoIter<S>;
    fn into_sources(self) -> Self::Iter {
        self.into_iter()
    }
}

impl<'a, S: Source + 'a> Sources for &'a Cow<'a, [S]>
where
    [S]: ToOwned,
{
    type Item = &'a S;
    type Iter = slice::Iter<'a, S>;
    fn into_sources(self) -> Self::Iter {
        <[S]>::iter(self)
    }
}


#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Sourced<I>(pub I);

impl<I: Iterator> Sourced<I>
where
    I::Item: Source,
{
    /// The wrapped iterator, unchanged — no controls have been filtered yet.
    #[must_use]
    pub fn into_inner(self) -> I {
        self.0
    }
}

impl<I: Iterator> Sources for Sourced<I>
where
    I::Item: Source,
{
    type Item = I::Item;
    type Iter = I;

    fn into_sources(self) -> Self::Iter {
        self.0
    }
}

impl<I: Iterator> Iterator for Sourced<I>
where
    I::Item: Source,
{
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<I: ExactSizeIterator> ExactSizeIterator for Sourced<I> where I::Item: Source {}

impl<I: DoubleEndedIterator> DoubleEndedIterator for Sourced<I>
where
    I::Item: Source,
{
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Arena;

    /// Every container impl, exercised. These used to recurse until the stack
    /// gave out — the whole point of the `into_sources` rename — so a test that
    /// merely *calls* each one is the regression guard.
    #[test]
    fn every_container_yields_its_sources() {
        let vec = vec![b'a', b'b'];
        let small: SmallVec<u8, 4> = SmallVec::from_buf([b'a', b'b']);
        let cow: Cow<'_, [u8]> = Cow::Borrowed(b"ab");

        assert_eq!('x'.sources().count(), 1);
        assert_eq!(Grapheme::SPACE.sources().count(), 1);
        assert_eq!("ab".sources().count(), 2);
        assert_eq!((&String::from("ab")).sources().count(), 2);
        assert_eq!(vec.as_slice().sources().count(), 2);
        assert_eq!([b'a', b'b'].sources().count(), 2);
        assert_eq!(vec.clone().sources().count(), 2);
        assert_eq!((&vec).sources().count(), 2);
        assert_eq!(small.clone().sources().count(), 2);
        assert_eq!((&small).sources().count(), 2);
        assert_eq!(Some(b'a').sources().count(), 1);
        assert_eq!(None::<u8>.sources().count(), 0);
        assert_eq!((&cow).sources().count(), 2);
    }

    #[test]
    fn sources_drops_controls() {
        assert_eq!(b"a\x1bb".sources().collect::<Vec<_>>(), b"ab");
        assert_eq!("a\x1bb".sources().collect::<String>(), "ab");
    }

    #[test]
    fn interned_only_reaches_the_arena_when_it_must() {
        let mut arena = Arena::new();
        let handles: Vec<_> = "a👨\u{200D}👩中"
            .interned(&mut arena)
            .map(Result::unwrap)
            .collect();

        assert_eq!(handles.len(), 3);
        assert!(handles[0].is_inline());
        assert!(handles[1].is_extended(), "a ZWJ sequence must intern");
        assert!(handles[2].is_inline());
        assert_eq!(arena.len(), 1);
    }

    /// The ASCII fast path must be indistinguishable from UAX #29, in both
    /// directions. `"\r\n"` is the case that makes this a real test rather than
    /// a formality: GB3 joins CRLF into one cluster, so ASCII alone is *not*
    /// enough to license one-byte-per-cluster.
    #[test]
    fn the_ascii_fast_path_agrees_with_segmentation() {
        for text in [
            "",
            "a",
            "hello world",
            "\r\n",
            "a\r\nb",
            "\r",
            "\n\n",
            "tabs\tand\0nuls",
            "café",
            "e\u{0301}",
            "中文字符",
            "👨\u{200D}👩\u{200D}👧 mixed 🇩🇪 ascii",
            "\u{7f}\u{20}",
        ] {
            let expected: Vec<&str> = text.graphemes(true).collect();
            assert_eq!(
                Clusters::new(text).collect::<Vec<_>>(),
                expected,
                "forward: {text:?}"
            );
            assert_eq!(
                Clusters::new(text).rev().collect::<Vec<_>>(),
                expected.iter().rev().copied().collect::<Vec<_>>(),
                "backward: {text:?}"
            );
            // Only the fast path promises an exact hint; the general path's is
            // whatever `unicode-segmentation` reports.
            if matches!(Clusters::new(text), Clusters::Ascii { .. }) {
                assert_eq!(
                    Clusters::new(text).size_hint(),
                    (expected.len(), Some(expected.len())),
                    "the fast path's size_hint is exact: {text:?}"
                );
            }
        }
    }

    /// The two ends must meet, not overlap — a `\r`-free ASCII string walked
    /// from both sides yields each byte exactly once.
    #[test]
    fn the_fast_path_meets_in_the_middle() {
        let mut clusters = Clusters::new("abcde");
        assert_eq!(clusters.next(), Some("a"));
        assert_eq!(clusters.next_back(), Some("e"));
        assert_eq!(clusters.next(), Some("b"));
        assert_eq!(clusters.next_back(), Some("d"));
        assert_eq!(clusters.next(), Some("c"));
        assert_eq!(clusters.next(), None);
        assert_eq!(clusters.next_back(), None);
    }

    /// The mint tiers drop controls too, but by testing the *handle's* class
    /// tag rather than reclassifying the source.
    #[test]
    fn minting_drops_controls() {
        let mut arena = Arena::new();
        assert_eq!("a\x1bb".inlined().count(), 2);
        assert_eq!("a\x1bb".interned(&mut arena).count(), 2);
        // ...and the raw tier keeps everything, which is what makes it the
        // primitive.
        assert_eq!("a\x1bb".into_sources().count(), 3);
    }
}
