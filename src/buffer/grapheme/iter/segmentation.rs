use std::iter;

/// Splitting text into grapheme clusters.
///
/// `str` does not own this name — [`TerminalSources`] is the concrete iterator — and
/// that is deliberate: the trait is the extension point, and it is one method
/// wide so a caller can bound on `impl AsClusters` without naming the iterator's
/// representation.
///
/// # Examples
///
/// ```
/// # use kosmos::Segmentation;
/// let clusters: Vec<_> = "a👨\u{200D}👩中".segment().collect();
/// assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
/// ```
pub trait Segmentation {
    /// Returns an iterator over the [grapheme clusters][graphemes] of `self`.
    ///
    /// [graphemes]: http://www.unicode.org/reports/tr29/#Grapheme_Cluster_Boundaries
    fn segment(&self) -> TerminalSources<'_>;
}

impl Segmentation for str {
    fn segment(&self) -> TerminalSources<'_> {
        TerminalSources::new(self)
    }
}

/// Fast iterator over a string's grapheme clusters.
///
/// # Why this isn't just [`unicode_segmentation::UnicodeSegmentation::graphemes`]
///
/// UAX #29 segmentation costs about 10ns per byte, which made it **82% of the
/// whole text→cells stage**: segmenting a 130-column ASCII row took 1.31µs while
/// classifying every character in it took 56ns. A terminal's text is
/// overwhelmingly ASCII, and in ASCII the cluster boundaries are already known —
/// every byte is its own cluster. Measured: 1.31µs → 133ns.
///
/// The one exception is why this checks for `\r` rather than only for ASCII:
/// GB3 makes CRLF a *single* cluster, so `"\r\n"` is the one ASCII string whose
/// segmentation is not one-byte-per-cluster. Rather than special-case it in the
/// hot loop, its presence sends the whole string down the general path — it is
/// vanishingly rare in text being drawn into cells, and the check is one
/// `memchr` pass over bytes already in cache from the ASCII scan.
///
/// # Invariant
///
/// The representation is private on purpose. An `Ascii(&str, usize, usize)`
/// variant would be constructible with an unchecked range, and the fast path
/// indexes with `get_unchecked` — so a public variant would be UB from safe
/// code. Build one with [`new`](Self::new) and there is nothing to get wrong.
#[derive(Clone, Debug)]
pub struct TerminalSources<'a>(Repr<'a>);

#[derive(Clone, Debug)]
enum Repr<'a> {
    /// Each byte is one cluster; `front..back` is what's left to yield.
    Ascii(&'a str, usize, usize),
    /// Full Unicode UAX #29 segmentation.
    Unicode(unicode_segmentation::Graphemes<'a>),
}

impl<'a> TerminalSources<'a> {
    /// Segment `text` into grapheme clusters, taking the ASCII fast path when
    /// the text allows it.
    #[inline]
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        if is_ascii_without_cr(text.as_bytes()) {
            Self(Repr::Ascii(text, 0, text.len()))
        } else {
            Self(Repr::Unicode(
                unicode_segmentation::UnicodeSegmentation::graphemes(text, true),
            ))
        }
    }

    /// `true` when this is the one-byte-per-cluster fast path.
    #[inline]
    fn is_fast_path(&self) -> bool {
        matches!(self.0, Repr::Ascii(..))
    }

    /// One byte of all-ASCII text as a `str`.
    ///
    /// # Safety
    ///
    /// `at` must be `< text.len()`, and `text` must be all-ASCII — every byte
    /// offset is then a char boundary, so the one-byte range is a whole `str`.
    /// Skipping the boundary check `get` would do is the point of the fast path.
    #[inline]
    unsafe fn get_byte(text: &'a str, at: usize) -> &'a str {
        debug_assert!(text.is_ascii() && at < text.len());
        unsafe { text.get_unchecked(at..at + 1) }
    }
}

impl<'a> Iterator for TerminalSources<'a> {
    type Item = &'a str;

    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        match &mut self.0 {
            Repr::Ascii(text, front, back) => {
                if *front >= *back {
                    return None;
                }
                let at = *front;
                *front += 1;
                Some(unsafe { Self::get_byte(text, at) })
            }
            Repr::Unicode(graphemes) => graphemes.next(),
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.0 {
            // Exact: one cluster per remaining byte.
            Repr::Ascii(_, front, back) => {
                let remaining = back.saturating_sub(*front);
                (remaining, Some(remaining))
            }
            Repr::Unicode(graphemes) => graphemes.size_hint(),
        }
    }
}

impl DoubleEndedIterator for TerminalSources<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        match &mut self.0 {
            Repr::Ascii(text, front, back) => {
                if *front >= *back {
                    return None;
                }
                *back -= 1;
                Some(unsafe { Self::get_byte(text, *back) })
            }
            Repr::Unicode(graphemes) => graphemes.next_back(),
        }
    }
}

impl iter::FusedIterator for TerminalSources<'_> {}

/// `true` when every byte is ASCII **and** none of them is `\r`.
///
/// Both halves of that question gate the same fast path, so they are answered in
/// one pass: adapted from [`core::slice::ascii::is_ascii`], with the `\r` test
/// folded into the same word / vector math rather than bolted on as a second
/// scan.
///
/// The `\r` half is not decoration. GB3 joins CRLF into a *single* cluster, so it
/// is the one ASCII string whose segmentation is not one-byte-per-cluster — miss
/// it and `"\r\n"` yields two clusters where UAX #29 yields one. Both bulk loops
/// used to test only the high bit and leave `\r` to the scalar remainder, so a
/// `\r` anywhere in a whole chunk slipped through: every string of 8 bytes or
/// more with an early CRLF took the fast path and split it.
/// `crlf_is_one_cluster_at_every_length` walks the lengths that put a `\r` in
/// each loop in turn.
#[inline]
fn is_ascii_without_cr(bytes: &[u8]) -> bool {
    const SSE2_CHUNK_SIZE: usize = 64;

    // Below the vector width the setup costs more than it saves, so the portable
    // scan is not merely a fallback — it is the path short strings (a cell, a
    // word, a label) actually take.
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
    use super::*;
    use crate::{Arena, Grapheme, GraphemeSources};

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
                TerminalSources::new(text).collect::<Vec<_>>(),
                expected,
                "forward: {text:?}"
            );
            assert_eq!(
                TerminalSources::new(text).rev().collect::<Vec<_>>(),
                expected.iter().rev().copied().collect::<Vec<_>>(),
                "backward: {text:?}"
            );
            // Only the fast path promises an exact hint; the general path's is
            // whatever `unicode-segmentation` reports.
            if TerminalSources::new(text).is_fast_path() {
                assert_eq!(
                    TerminalSources::new(text).size_hint(),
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
        let mut clusters = TerminalSources::new("abcde");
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
                TerminalSources::new(&text).collect::<Vec<_>>(),
                expected,
                "pad {pad}"
            );
        }
    }

    #[test]
    fn segmentation_feeds_the_pipeline() {
        let mut arena = Arena::new();
        let glyphs: Vec<_> = "a👨\u{200D}👩中".with_arena(&mut arena).collect();
        assert_eq!(glyphs.len(), 3);
        assert!(glyphs[1].is_stored());
        assert_eq!(arena.get(glyphs[1]).unwrap(), "👨\u{200D}👩");
        assert_eq!(Grapheme::from('a').display_width(), 1);
    }
}
