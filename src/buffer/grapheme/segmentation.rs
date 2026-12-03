use std::iter::FusedIterator;

#[inline]
pub fn segmentation(s: &str) -> Segmentation<'_> {
    Segmentation::new(s)
}

pub trait SegmentationExt {
    fn segment(&self) -> Segmentation<'_>;
}

impl SegmentationExt for str {
    #[inline]
    fn segment(&self) -> Segmentation<'_> {
        Segmentation::new(self)
    }
}

impl SegmentationExt for String {
    #[inline]
    fn segment(&self) -> Segmentation<'_> {
        Segmentation::new(self)
    }
}

/// Optimized iterator over a string's grapheme clusters.
///
/// ## Why not [`UnicodeSegmentation::graphemes`][unicode_segmentation]?
///
/// UAX #29 segmentation cost ~10ns per byte and roughly 82% of putting text into
/// [`Buffer`] [`Cell`]s. Segmenting a 130-column ASCII row took 1.31µs while
/// classifying every character in it took 56ns.
///
/// Because terminal text is overwhelmingly ASCII and every non-`\r` ASCII byte is
/// its own grapheme cluster, this fast path avoids full UAX #29 state machines.
///
/// > GB3 makes CRLF (`"\r\n"`) a *single* cluster, so it is the one ASCII
/// > sequence whose segmentation is not one-byte-per-cluster. Rejecting any `\r`
/// > during the scan routes such strings to the general UAX #29 path.
///
/// ## Invariant
///
/// The representation is private on purpose. An `Ascii(&str, usize, usize)`
/// variant would be constructible with an unchecked range.
///
/// [unicode_segmentation]: unicode_segmentation::UnicodeSegmentation::graphemes
#[derive(Clone, Debug)]
pub struct Segmentation<'a>(Repr<'a>);

#[derive(Clone, Debug)]
enum Repr<'a> {
    /// Each byte is one cluster; `front..back` is what's left to yield.
    Ascii(&'a str, usize, usize),
    /// Full Unicode UAX #29 segmentation.
    Unicode(unicode_segmentation::Graphemes<'a>),
}

impl<'a> Segmentation<'a> {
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
    #[allow(dead_code)]
    fn is_ascii(&self) -> bool {
        matches!(self.0, Repr::Ascii(..))
    }

    /// One byte of all-ASCII text as a `str`.
    ///
    /// # Safety
    ///
    /// `at` must be strictly less than `text.len()`, and `text` must be all-ASCII
    /// without `\r` — every byte offset is then a valid char boundary and a
    /// single-byte grapheme cluster.
    #[inline]
    unsafe fn get_byte(text: &'a str, at: usize) -> &'a str {
        debug_assert!(text.is_ascii() && at < text.len());
        unsafe { text.get_unchecked(at..at + 1) }
    }
}

impl<'a> Iterator for Segmentation<'a> {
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
            Repr::Ascii(_, front, back) => {
                let remaining = back.saturating_sub(*front);
                (remaining, Some(remaining))
            }
            Repr::Unicode(graphemes) => graphemes.size_hint(),
        }
    }

    #[inline]
    fn count(self) -> usize {
        match self.0 {
            Repr::Ascii(_, front, back) => back.saturating_sub(front),
            Repr::Unicode(graphemes) => graphemes.count(),
        }
    }

    #[inline]
    fn last(mut self) -> Option<Self::Item> {
        match &mut self.0 {
            Repr::Ascii(text, front, back) => {
                if *front >= *back {
                    None
                } else {
                    *back -= 1;
                    Some(unsafe { Self::get_byte(text, *back) })
                }
            }
            Repr::Unicode(graphemes) => graphemes.last(),
        }
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        match &mut self.0 {
            Repr::Ascii(text, front, back) => {
                let remaining = back.saturating_sub(*front);
                if n >= remaining {
                    *front = *back;
                    None
                } else {
                    let at = *front + n;
                    *front = at + 1;
                    Some(unsafe { Self::get_byte(text, at) })
                }
            }
            Repr::Unicode(graphemes) => graphemes.nth(n),
        }
    }

    #[inline]
    fn fold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        match self.0 {
            Repr::Ascii(text, front, back) => {
                let mut acc = init;
                let mut idx = front;
                while idx < back {
                    // SAFETY: `text` is ASCII without `\r` and `front <= idx < back <= text.len()`.
                    let item = unsafe { Self::get_byte(text, idx) };
                    acc = f(acc, item);
                    idx += 1;
                }
                acc
            }
            Repr::Unicode(graphemes) => graphemes.fold(init, f),
        }
    }
}

impl DoubleEndedIterator for Segmentation<'_> {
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

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        match &mut self.0 {
            Repr::Ascii(text, front, back) => {
                let remaining = back.saturating_sub(*front);
                if n >= remaining {
                    *back = *front;
                    None
                } else {
                    *back -= n + 1;
                    Some(unsafe { Self::get_byte(text, *back) })
                }
            }
            Repr::Unicode(graphemes) => graphemes.nth_back(n),
        }
    }

    #[inline]
    fn rfold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        match self.0 {
            Repr::Ascii(text, front, back) => {
                let mut acc = init;
                let mut idx = back;
                while idx > front {
                    idx -= 1;
                    // SAFETY: `text` is ASCII without `\r` and `front <= idx < back <= text.len()`.
                    let item = unsafe { Self::get_byte(text, idx) };
                    acc = f(acc, item);
                }
                acc
            }
            Repr::Unicode(graphemes) => graphemes.rfold(init, f),
        }
    }
}

impl FusedIterator for Segmentation<'_> {}
impl ExactSizeIterator for Segmentation<'_> {}
const USIZE_SIZE: usize = size_of::<usize>();
/// `0x0101…01` — one in the low bit of every byte.
const LOW_ONES: usize = usize::MAX / 255;
/// `0x8080…80` — high bit of every byte (`>= 0x80` is non-ASCII).
const NONASCII_MASK: usize = LOW_ONES * 0x80;
/// `0x0d0d…0d` — `\r` in every byte.
const CR_MASK: usize = LOW_ONES * b'\r' as usize;

/// Returns non-zero bits if `word` contains any byte equal to `\r`.
#[inline]
const fn cr_zero_byte_mask(word: usize) -> usize {
    let x = word ^ CR_MASK;
    x.wrapping_sub(LOW_ONES) & !x & NONASCII_MASK
}

/// Returns `true` when every byte of `word` is ASCII (`< 0x80`) and not `\r`.
#[inline]
const fn word_is_ascii_without_cr(word: usize) -> bool {
    ((word & NONASCII_MASK) | cr_zero_byte_mask(word)) == 0
}

/// Reads an unaligned `usize` at `ptr.add(offset)`.
///
/// # Safety
///
/// Caller must guarantee `offset + USIZE_SIZE <= len` for the allocation
/// backing `ptr`.
#[inline]
unsafe fn read_word_at(ptr: *const u8, offset: usize) -> usize {
    // SAFETY: Caller ensures `offset + USIZE_SIZE` is within bounds.
    let bytes = unsafe { ptr.add(offset).cast::<[u8; USIZE_SIZE]>().read_unaligned() };
    usize::from_ne_bytes(bytes)
}

/// `true` when every byte is ASCII **and** none of them is `\r`.
#[inline]
fn is_ascii_without_cr(bytes: &[u8]) -> bool {
    const SSE2_CHUNK_SIZE: usize = 64;

    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    if bytes.len() >= SSE2_CHUNK_SIZE {
        return is_ascii_without_cr_sse2(bytes);
    }

    is_ascii_without_cr_words(bytes)
}

/// Word-at-a-time scan with an overlapping-ends fast path for medium lengths.
#[inline]
fn is_ascii_without_cr_words(bytes: &[u8]) -> bool {
    let len = bytes.len();
    if len == 0 {
        return true;
    }

    if len < USIZE_SIZE {
        return bytes.iter().all(|&b| b < 0x80 && b != b'\r');
    }

    let ptr = bytes.as_ptr();

    // For strings up to `4 * USIZE_SIZE` (e.g., 32 bytes on 64-bit), overlapping
    // word loads cover the whole slice without loop overhead.
    if len <= 4 * USIZE_SIZE {
        // SAFETY: `len >= USIZE_SIZE`, so both `0..USIZE_SIZE` and
        // `len - USIZE_SIZE..len` are valid.
        unsafe {
            if !word_is_ascii_without_cr(read_word_at(ptr, 0))
                || !word_is_ascii_without_cr(read_word_at(ptr, len - USIZE_SIZE))
            {
                return false;
            }
            if len > 2 * USIZE_SIZE {
                if !word_is_ascii_without_cr(read_word_at(ptr, USIZE_SIZE))
                    || !word_is_ascii_without_cr(read_word_at(ptr, len - 2 * USIZE_SIZE))
                {
                    return false;
                }
            }
        }
        return true;
    }

    let (chunks, remainder) = bytes.as_chunks::<USIZE_SIZE>();
    for chunk in chunks {
        let word = usize::from_ne_bytes(*chunk);
        if !word_is_ascii_without_cr(word) {
            return false;
        }
    }

    remainder.iter().all(|&b| b < 0x80 && b != b'\r')
}

/// 64 bytes per iteration with SSE2, hoisting the `\r` broadcast outside the loop.
#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
#[inline]
#[allow(clippy::cast_ptr_alignment)]
fn is_ascii_without_cr_sse2(bytes: &[u8]) -> bool {
    use core::arch::x86_64::{
        __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8,
    };

    let (chunks, rest) = bytes.as_chunks::<64>();

    // SAFETY: SSE2 is available on x86_64 when `target_feature = "sse2"` is enabled,
    // and each `chunk` is an exact `[u8; 64]`.
    unsafe {
        let cr = _mm_set1_epi8(b'\r' as i8);

        for chunk in chunks {
            let ptr = chunk.as_ptr();
            let a1 = _mm_loadu_si128(ptr.cast::<__m128i>());
            let a2 = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
            let b1 = _mm_loadu_si128(ptr.add(32).cast::<__m128i>());
            let b2 = _mm_loadu_si128(ptr.add(48).cast::<__m128i>());

            let non_ascii = _mm_or_si128(_mm_or_si128(a1, a2), _mm_or_si128(b1, b2));
            let carriage_returns = _mm_or_si128(
                _mm_or_si128(_mm_cmpeq_epi8(a1, cr), _mm_cmpeq_epi8(a2, cr)),
                _mm_or_si128(_mm_cmpeq_epi8(b1, cr), _mm_cmpeq_epi8(b2, cr)),
            );

            if _mm_movemask_epi8(_mm_or_si128(non_ascii, carriage_returns)) != 0 {
                return false;
            }
        }
    }

    is_ascii_without_cr_words(rest)
}
