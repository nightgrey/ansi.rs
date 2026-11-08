//! [`Cluster`] — resolved grapheme text, borrowed or materialised.
//!
//! A [`Grapheme`](super::Grapheme) is a `u32`. Resolving one to text has two
//! shapes and only two:
//!
//! - **extended** — the cluster bytes live in the [`Arena`](super::Arena), so
//!   the text can be *borrowed* from it;
//! - **inline** — the payload is a Unicode scalar, so there are no bytes to
//!   borrow anywhere and the UTF-8 must be *materialised* into a buffer.
//!
//! Nothing can return `&str` for both — hence this type. It is the single
//! return shape of [`GraphemeContext::get`](super::GraphemeContext::get), and
//! it derefs to `str`, so call sites read as if it were one.
//!
//! The representation is private on purpose: `as_str` resolves inline bytes
//! with [`str::from_utf8_unchecked`], which is sound only because every
//! constructor of `Repr::Inline` writes valid UTF-8 — the manual encoder in
//! `from_char`, or a byte that has been checked ASCII.

use std::borrow::Borrow;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use unicode_width::UnicodeWidthStr;

/// Resolved text for one grapheme cluster.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Cluster<'a>(Repr<'a>);

#[derive(Clone, Copy)]
enum Repr<'a> {
    /// UTF-8 of a single scalar, written by [`char::encode_utf8`], plus its
    /// length. Bytes past `len` are zero and never read.
    Inline([u8; 4], u8),
    /// Cluster bytes borrowed from an arena.
    Borrowed(&'a str),
}

impl<'a> Cluster<'a> {
    /// A single space.
    pub const SPACE: Self = Self(Repr::Inline([b' ', 0, 0, 0], 1));
    /// The empty cluster — what a continuation or zero-payload handle resolves
    /// to. Writing it to the wire emits nothing, which is the correct
    /// behaviour for both.
    pub const EMPTY: Self = Self(Repr::Inline([0; 4], 0));

    /// U+FFFD REPLACEMENT CHARACTER
    pub const REPLACEMENT: Self = Self(Repr::Inline([0xEF, 0xBF, 0xBD, 0], 3));

    /// Build from anything convertible — `char`, `&str`, `&String`.
    #[inline]
    pub fn new<T: Into<Self>>(source: T) -> Self {
        source.into()
    }

    /// Borrow cluster bytes that are already valid UTF-8.
    ///
    /// `const` so [`Arena::get`](super::Arena::get) can be; the only caller is
    /// the arena, whose spans are whole `str`s by construction.
    #[inline]
    pub(crate) const fn borrowed(text: &'a str) -> Self {
        Self(Repr::Borrowed(text))
    }

    /// A single scalar, encoded inline.
    ///
    /// `const` and allocation-free so [`Grapheme::as_cluster`] can be `const`
    /// too — `char::encode_utf8` is not. The four arms are the UTF-8 encoding
    /// lengths; `the_manual_encoder_agrees_with_std` checks every scalar against
    /// [`char::encode_utf8`].
    ///
    /// [`Grapheme::as_cluster`]: super::Grapheme::as_cluster
    #[inline]
    pub(crate) const fn from_char(value: char) -> Self {
        let code = value as u32;
        let (bytes, len) = if code < 0x80 {
            ([code as u8, 0, 0, 0], 1)
        } else if code < 0x800 {
            (
                [
                    (0b1100_0000 | (code >> 6)) as u8,
                    (0b1000_0000 | (code & 0b0011_1111)) as u8,
                    0,
                    0,
                ],
                2,
            )
        } else if code < 0x1_0000 {
            (
                [
                    (0b1110_0000 | (code >> 12)) as u8,
                    (0b1000_0000 | ((code >> 6) & 0b0011_1111)) as u8,
                    (0b1000_0000 | (code & 0b0011_1111)) as u8,
                    0,
                ],
                3,
            )
        } else {
            (
                [
                    (0b1111_0000 | (code >> 18)) as u8,
                    (0b1000_0000 | ((code >> 12) & 0b0011_1111)) as u8,
                    (0b1000_0000 | ((code >> 6) & 0b0011_1111)) as u8,
                    (0b1000_0000 | (code & 0b0011_1111)) as u8,
                ],
                4,
            )
        };

        Self(Repr::Inline(bytes, len))
    }

    /// The cluster's text.
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &str {
        match &self.0 {
            // SAFETY: `Repr` is private, so `Inline` bytes can only have come
            // from `from_char`, `SPACE` or `EMPTY`, or from the `u8` conversion,
            // which asserts ASCII; `len` is that encoding's length in either
            // case.
            Repr::Inline(buf, len) => unsafe {
                std::str::from_utf8_unchecked(buf.split_at(*len as usize).0)
            },
            Repr::Borrowed(s) => s,
        }
    }

    /// The cluster's bytes — what the encoder writes to the wire.
    #[inline]
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }

    /// Length in UTF-8 bytes.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.as_str().len()
    }

    /// `true` when the cluster has no bytes.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `true` when the text is materialised in the cluster rather than
    /// borrowed from an arena.
    #[inline]
    #[must_use]
    pub const fn is_inline(&self) -> bool {
        matches!(self.0, Repr::Inline(..))
    }
}

impl<'a> From<&'a str> for Cluster<'a> {
    #[inline]
    fn from(value: &'a str) -> Self {
        Self(Repr::Borrowed(value))
    }
}

impl<'a> From<&'a String> for Cluster<'a> {
    #[inline]
    fn from(value: &'a String) -> Self {
        // `value` derefs to `&str`, but writing `Self::from(value)` here selected
        // *this impl* and recursed until the stack ran out.
        Self::from(value.as_str())
    }
}

impl From<u8> for Cluster<'_> {
    #[inline]
    fn from(value: u8) -> Self {
        assert!(value.is_ascii(), "Cluster::from: byte is not ASCII");
        Self(Repr::Inline([value, 0, 0, 0], 1))
    }
}
impl From<char> for Cluster<'_> {
    #[inline]
    fn from(value: char) -> Self {
        Self::from_char(value)
    }
}

const impl Deref for Cluster<'_> {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

const impl Borrow<str> for Cluster<'_> {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

const impl AsRef<str> for Cluster<'_> {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

const impl AsRef<[u8]> for Cluster<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl fmt::Display for Cluster<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl fmt::Debug for Cluster<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl UnicodeWidthStr for Cluster<'_> {
    fn width(&self) -> usize {
        UnicodeWidthStr::width(self.as_str())
    }

    fn width_cjk(&self) -> usize {
        UnicodeWidthStr::width_cjk(self.as_str())
    }
}

// Equality and hashing are by *content*, never by representation: the same text
// inline and borrowed must compare and hash alike, or a `Cluster` key would
// depend on which side of the arena boundary it came from.
impl PartialEq for Cluster<'_> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Cluster<'_> {}

impl Hash for Cluster<'_> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialOrd for Cluster<'_> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cluster<'_> {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl PartialEq<str> for Cluster<'_> {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<Cluster<'_>> for str {
    #[inline]
    fn eq(&self, other: &Cluster<'_>) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<&str> for Cluster<'_> {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<Cluster<'_>> for &str {
    #[inline]
    fn eq(&self, other: &Cluster<'_>) -> bool {
        *self == other.as_str()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_and_borrowed_agree() {
        let inline = Cluster::new('é');
        let borrowed = Cluster::new("é");
        assert!(inline.is_inline() && !borrowed.is_inline());
        assert_eq!(inline, borrowed);
        assert_eq!(inline.as_str(), "é");
        assert_eq!(inline.as_bytes(), "é".as_bytes());
    }

    /// `From<&String>` used to spell `Self::from(value)`, which selected *itself*
    /// — deref coercion to `&str` never got a chance — and overflowed the stack.
    #[test]
    fn a_borrowed_string_borrows_its_str() {
        let owned = String::from("é");
        let borrowed = Cluster::new(&owned);

        assert!(!borrowed.is_inline());
        assert_eq!(borrowed, "é");
        assert_eq!(borrowed.as_str(), "é");
    }

    /// `Cluster::from_char` is a hand-written UTF-8 encoder (the standard one is
    /// not `const`), so every scalar is checked against it.
    #[test]
    fn the_manual_encoder_agrees_with_std() {
        for code in 0u32..=0x0010_FFFF {
            let Some(c) = char::from_u32(code) else {
                continue;
            };
            let mut expected = [0u8; 4];
            let expected = c.encode_utf8(&mut expected);

            assert_eq!(Cluster::new(c).as_str(), expected, "U+{code:04X}");
        }
    }

    #[test]
    fn four_byte_scalar_fits_inline() {
        let c = Cluster::new('🎉');
        assert_eq!(c.len(), 4);
        assert_eq!(c.as_str(), "🎉");
    }

    #[test]
    fn empty_is_empty() {
        assert!(Cluster::EMPTY.is_empty());
        assert_eq!(Cluster::EMPTY.as_bytes(), b"");
        assert_eq!(Cluster::SPACE, " ");
    }

    #[test]
    fn ascii_bytes_resolve() {
        assert_eq!(Cluster::new(b'a'), "a");
        assert_eq!(Cluster::new(0), "\0");
        assert_eq!(Cluster::new(0x7f).len(), 1);
    }

    /// A lone byte >= 0x80 is not valid UTF-8, and `as_str` resolves inline
    /// bytes with `from_utf8_unchecked` — so this has to be rejected at the
    /// door, not merely produce a wrong glyph.
    #[test]
    #[should_panic(expected = "not ASCII")]
    fn a_non_ascii_byte_is_rejected() {
        let _ = Cluster::new(0x80);
    }

    #[test]
    fn derefs_to_str() {
        let c = Cluster::new("👍");
        assert!(c.starts_with('👍'));
        assert_eq!(&*c, "👍");
    }
}
