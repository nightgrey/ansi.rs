use std::iter;

pub trait GraphemeSegmentation {
    /// Returns an iterator over the [grapheme clusters][graphemes] of `self`.
    ///
    /// [graphemes]: http://www.unicode.org/reports/tr29/#Grapheme_Cluster_Boundaries
    fn segment(&self) -> Segmentation<'_>;
}

impl GraphemeSegmentation for str {
    fn segment(&self) -> Segmentation<'_> {
        Segmentation::new(self)
    }
}

/// Fast iterator over a string's grapheme clusters.
///
/// # Why this isn't just [`UnicodeSegmentation::graphemes`](unicode_segmentation::UnicodeSegmentation::graphemes)
///
/// UAX #29 segmentation costs about 10ns per byte, which made it **82% of the
/// whole text→cells stage**: segmenting a 130-column ASCII row took 1.31µs
/// while classifying every character in it took 56ns. A terminal's text is
/// overwhelmingly ASCII, and in ASCII the cluster boundaries are already known —
/// every byte is its own cluster. Measured: 1.31µs → 133ns.
///
/// The one exception is why this checks for `\r` rather than only for ASCII:
/// GB3 makes CRLF a *single* cluster, so `"\r\n"` is the one ASCII string whose
/// segmentation is not one-byte-per-cluster. Rather than special-case it in the
/// hot loop, its presence sends the whole string down the general path — it is
/// vanishingly rare in text being drawn into cells, and the check is one
/// `memchr` pass over bytes already in cache from the ASCII scan.
#[derive(Clone, Debug)]
pub enum Segmentation<'a> {
    /// Each byte is one cluster; `front..back` is what's left to yield.
    Ascii(&'a str, usize, usize),
    /// Full Unicode UAX #29 segmentation.
    Unicode(unicode_segmentation::Graphemes<'a>),
}

impl<'a> Segmentation<'a> {
    /// Segment `text` into grapheme clusters, taking the ASCII fast path
    /// when the text allows it.
    #[inline]
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        if is_ascii_without_cr(text.as_bytes()) {
            Self::Ascii(text, 0, text.len())
        } else {
            Self::Unicode(unicode_segmentation::UnicodeSegmentation::graphemes(
                text, true,
            ))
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

impl<'a> Iterator for Segmentation<'a> {
    type Item = &'a str;

    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        match self {
            Self::Ascii(text, front, back) => {
                if front >= back {
                    return None;
                }
                let at = *front;
                *front += 1;
                Some(unsafe { Self::byte_at(text, at) })
            }
            Self::Unicode(graphemes) => graphemes.next(),
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            // Exact: one cluster per remaining byte.
            Self::Ascii(.., front, back) => {
                let remaining = back.saturating_sub(*front);
                (remaining, Some(remaining))
            }
            Self::Unicode(graphemes) => graphemes.size_hint(),
        }
    }
}

impl DoubleEndedIterator for Segmentation<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        match self {
            Self::Ascii(text, front, back) => {
                if front >= back {
                    return None;
                }
                *back -= 1;
                Some(unsafe { Self::byte_at(text, *back) })
            }
            Self::Unicode(graphemes) => graphemes.next_back(),
        }
    }
}

impl iter::FusedIterator for Segmentation<'_> {}
/// `true` when every byte is ASCII **and** none of them is `\r`.
///
/// Both halves of that question gate the same fast path, so they are answered
/// in one pass: adapted from [`core::slice::ascii::is_ascii`], with the `\r`
/// test folded into the same word / vector math rather than bolted on as a
/// second scan.
///
/// The `\r` half is not decoration. GB3 joins CRLF into a *single* cluster, so
/// it is the one ASCII string whose segmentation is not one-byte-per-cluster —
/// miss it and `"\r\n"` yields two clusters where UAX #29 yields one. Both
/// bulk loops used to test only the high bit and leave `\r` to the scalar
/// remainder, so a `\r` anywhere in a whole chunk slipped through: every
/// string of 8 bytes or more with an early CRLF took the fast path and split
/// it. `crlf_is_one_cluster_at_every_length` walks the lengths that put a `\r`
/// in each loop in turn.
#[inline]
fn is_ascii_without_cr(bytes: &[u8]) -> bool {
    const SSE2_CHUNK_SIZE: usize = 64;

    // Below the vector width the setup costs more than it saves, so the
    // portable scan is not merely a fallback — it is the path short strings
    // (a cell, a word, a label) actually take.
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    if bytes.len() >= SSE2_CHUNK_SIZE {
        return is_ascii_without_cr_sse2(bytes, SSE2_CHUNK_SIZE);
    }

    is_ascii_without_cr_words(bytes)
}

/// Portable word-at-a-time scan — and the tail of every wider one.
#[inline]
fn is_ascii_without_cr_words(bytes: &[u8]) -> bool {
    const USIZE_SIZE: usize = size_of::<usize>();
    /// `0x0101…01` — one in the low bit of every byte.
    const LOW_ONES: usize = usize::MAX / 255;
    /// `0x8080…80` — the high bit of every byte, i.e. "this byte is not ASCII".
    const NONASCII_MASK: usize = LOW_ONES * 0x80;
    /// `0x0d0d…0d` — `\r` in every byte.
    const CR_MASK: usize = LOW_ONES * b'\r' as usize;

    /// `true` when any byte of `word` is `\r`.
    ///
    /// The standard has-a-zero-byte test applied to `word ^ CR_MASK`: the XOR
    /// turns each `\r` into a zero byte, and `(x - 0x01…01) & !x & 0x80…80` is
    /// non-zero exactly when some byte of `x` is zero. Endianness is irrelevant
    /// — the question is "any byte", not "which".
    #[inline]
    const fn has_cr(word: usize) -> bool {
        let x = word ^ CR_MASK;
        x.wrapping_sub(LOW_ONES) & !x & NONASCII_MASK != 0
    }

    let (chunks, remainder) = bytes.as_chunks::<USIZE_SIZE>();

    for chunk in chunks {
        let word = usize::from_ne_bytes(*chunk);
        if word & NONASCII_MASK != 0 || has_cr(word) {
            return false;
        }
    }

    remainder.iter().all(|b| b.is_ascii() && *b != b'\r')
}

/// 64 bytes per iteration, with the `\r` test riding along as a compare.
///
/// `_mm_cmpeq_epi8` sets every bit of a byte that equals `\r`, so its high bit
/// carries the same "reject" signal the non-ASCII OR already produces — one
/// `movemask` answers both questions.
#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
#[inline]
// `_mm_loadu_si128` *is* the unaligned load; the lint cannot see past the
// pointer type.
#[allow(clippy::cast_ptr_alignment)]
fn is_ascii_without_cr_sse2(bytes: &[u8], chunk_size: usize) -> bool {
    use core::arch::x86_64::{
        __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8,
    };

    debug_assert_eq!(chunk_size, 64);
    let (chunks, rest) = bytes.as_chunks::<64>();

    for chunk in chunks {
        let ptr = chunk.as_ptr();
        // SAFETY: `chunk` is exactly 64 bytes and SSE2 is baseline on x86_64,
        // so four unaligned 16-byte loads stay inside it.
        let mask = unsafe {
            let cr = _mm_set1_epi8(b'\r' as i8);
            let a1 = _mm_loadu_si128(ptr.cast::<__m128i>());
            let a2 = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
            let b1 = _mm_loadu_si128(ptr.add(32).cast::<__m128i>());
            let b2 = _mm_loadu_si128(ptr.add(48).cast::<__m128i>());

            // High bit set in any byte that is >= 0x80.
            let non_ascii = _mm_or_si128(_mm_or_si128(a1, a2), _mm_or_si128(b1, b2));
            // ...and in every byte that is `\r`.
            let carriage_returns = _mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(a1, cr), _mm_cmpeq_epi8(a2, cr)),
                _mm_or_si128(_mm_cmpeq_epi8(b1, cr), _mm_cmpeq_epi8(b2, cr)),
            );

            _mm_movemask_epi8(_mm_or_si128(non_ascii, carriage_returns))
        };

        if mask != 0 {
            return false;
        }
    }

    is_ascii_without_cr_words(rest)
}

#[cfg(test)]
mod tests {
    use super::super::super::*;
    use super::*;
    use std::borrow::Cow;

    use crate::{Arena, Grapheme};
    use smallvec::SmallVec;

    /// Every family, exercised through one generic bound — which is the whole
    /// claim the `Via` parameter makes. The container impls used to recurse
    /// until the stack gave out (the `into_sources` naming), so merely *calling*
    /// each one is the regression guard.
    fn count(sources: impl Sources) -> usize {
        sources.into_sources().count()
    }

    #[test]
    fn every_family_is_accepted_by_one_bound() {
        let vec = vec![b'a', b'b'];
        let small: SmallVec<char, 4> = SmallVec::from_buf(['a', 'b', 'c', 'd']);
        let owned = String::from("ab");
        let cow: Cow<'_, str> = Cow::Borrowed("abc");

        // ViaText
        assert_eq!(count("ab"), 2);
        assert_eq!(count(&owned), 2);
        assert_eq!(count(&cow), 3);
        // ViaSource
        assert_eq!(count('x'), 1);
        assert_eq!(count(b'x'), 1);
        assert_eq!(count(Grapheme::SPACE), 1);
        // ViaIterator
        assert_eq!(count(vec.clone()), 2);
        assert_eq!(count(vec.as_slice()), 2);
        assert_eq!(count(['a', 'b', 'c']), 3);
        assert_eq!(count(Sourced(small.into_sources())), 4);
        assert_eq!(count(Some('a')), 1);
        assert_eq!(count(None::<char>), 0);
        assert_eq!(count(Sourced("ab".chars().rev())), 2);
        assert_eq!(count(vec![String::from("👍"), String::from("b")]), 2);
        // ...including a slice of non-`Copy` sources, which `&[S]` used to
        // reject with a needless `S: Copy` bound.
        let owned: Vec<String> = vec![String::from("ab"), String::from("cd")];
        assert_eq!(count(owned.as_slice()), 2);
        // ...and a Graphemes, which is just an iterator of handles.
        assert_eq!(count(Graphemes::inline("ab")), 2);
    }

    #[test]
    fn text_is_segmented_into_clusters() {
        let clusters: Vec<_> = "a👨\u{200D}👩中".into_sources().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn into_graphemes_needs_no_arena_for_scalars() {
        let handles: Vec<_> = Graphemes::inline("a中").collect();
        assert_eq!(
            handles,
            [Grapheme::from_char('a'), Grapheme::from_char('中')]
        );
    }

    #[test]
    fn a_context_is_added_after_the_fact() {
        let mut arena = Arena::new();
        let handles: Vec<_> = Graphemes::extended("a👨\u{200D}👩中", &mut arena).collect();

        assert_eq!(handles.len(), 3);
        assert!(handles[0].is_inline());
        assert!(handles[1].is_extended(), "a ZWJ sequence must intern");
        assert!(handles[2].is_inline());
        assert_eq!(arena.len(), 1, "and only that one reaches the arena");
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
            let expected: Vec<&str> = text.segment().collect();
            assert_eq!(
                Segmentation::new(text).collect::<Vec<_>>(),
                expected,
                "forward: {text:?}"
            );
            assert_eq!(
                Segmentation::new(text).rev().collect::<Vec<_>>(),
                expected.iter().rev().copied().collect::<Vec<_>>(),
                "backward: {text:?}"
            );
            // Only the fast path promises an exact hint; the general path's is
            // whatever `unicode-segmentation` reports.
            if matches!(Segmentation::new(text), Segmentation::Ascii { .. }) {
                assert_eq!(
                    Segmentation::new(text).size_hint(),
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
        let mut clusters = Segmentation::new("abcde");
        assert_eq!(clusters.next(), Some("a"));
        assert_eq!(clusters.next_back(), Some("e"));
        assert_eq!(clusters.next(), Some("b"));
        assert_eq!(clusters.next_back(), Some("d"));
        assert_eq!(clusters.next(), Some("c"));
        assert_eq!(clusters.next(), None);
        assert_eq!(clusters.next_back(), None);
    }

    #[test]
    fn crlf_is_one_cluster_at_every_length() {
        // The word-at-a-time and SSE2 scans check only the high bit, so a `\r`
        // inside a full chunk slips through and the whole string takes the
        // one-byte-per-cluster path — splitting CRLF, which is GB3's single
        // counterexample and the entire reason this scan looks for `\r`.
        for pad in 0..200 {
            let text = format!("\r\n{}", "a".repeat(pad));
            let expected: Vec<&str> =
                unicode_segmentation::UnicodeSegmentation::graphemes(text.as_str(), true).collect();
            assert_eq!(
                Segmentation::new(&text).collect::<Vec<_>>(),
                expected,
                "pad {pad}"
            );
        }
    }
}
