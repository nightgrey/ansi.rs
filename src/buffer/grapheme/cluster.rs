use crate::{Grapheme, GraphemeError};
use maybe::Maybe;
use std::borrow::Borrow;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

/// Resolved text for one glyph.
///
/// This is the other half of [`Grapheme`](crate::Grapheme): the handle is four bytes
/// that *stand for* a cluster, and a `Grapheme` is the cluster itself. It is
/// `Copy` and has no destructor, because its two representations are both
/// borrows:
///
/// - **inline** — the UTF-8 of a single scalar, encoded into the value by [`From<char>`].
///   This is what an inline glyph resolves to with no arena.
/// - **extende** — the bytes of an interned cluster, borrowed from the [`Arena`](crate::Arena)
///   that stored them.
///
/// Equality, ordering and hashing are by **content**, never by representation:
/// the same text materialised and borrowed must compare and hash alike, or a
/// lookup keyed by a `Grapheme` would depend on which side of the arena boundary
/// it came from.
///
/// # Examples
///
/// ```
/// # use kosmos::{Arena, Grapheme, Context, ContextMut};
/// let mut arena = Arena::new();
/// let glyph = arena.try_insert("e\u{0301}").unwrap();
///
/// assert_eq!(arena.get(glyph).unwrap(), "e\u{0301}");
/// // A scalar needs no arena at all.
/// assert_eq!(Grapheme::from('é').as_cluster().unwrap(), "é");
/// ```
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Cluster<'a>(Repr<'a>);

#[derive(Clone, Copy)]
enum Repr<'a> {
    /// UTF-8 of a single scalar, written by [`char::encode_utf8`], plus its
    /// length. Bytes past `len` are zero and never read.
    Inline([u8; 4], u8),
    /// Cluster bytes borrowed from an arena.
    Extended(&'a str),
}

impl<'a> Cluster<'a> {
    pub const EMPTY: Self = Self(Repr::Inline([0; 4], 0));
    /// The glyph's text.
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &str {
        match &self.0 {
            // SAFETY: `Repr` is private, so `Inline` bytes can only have come
            // from `From<char>`, which writes exactly `char::encode_utf8`'s
            // output and its length. An empty value is a valid empty `str`.
            Repr::Inline(buf, len) => unsafe {
                std::str::from_utf8_unchecked(buf.split_at(*len as usize).0)
            },
            Repr::Extended(s) => s,
        }
    }

    /// The glyph's bytes — what the encoder writes to the wire.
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

    /// `true` when the glyph has no bytes.
    ///
    /// For a glyph whose *payload* is empty, see [`Cluster::is_blank`].
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The base char of the cluster, if it has text.
    ///
    /// This is the only char that can make a cluster a control: a control is
    /// always a cluster of its own, so nothing after the base can turn a cluster
    /// into one.
    #[inline]
    #[must_use]
    pub fn first_char(&self) -> Option<char> {
        self.as_str().chars().next()
    }

    /// `true` when the text inline in the value rather than borrowed
    /// from an arena.
    #[inline]
    #[must_use]
    pub const fn is_inline(&self) -> bool {
        matches!(self.0, Repr::Inline(..))
    }

    /// `true` when the text inline in the value rather than borrowed
    /// from an arena.
    #[inline]
    #[must_use]
    pub const fn is_extended(&self) -> bool {
        matches!(self.0, Repr::Extended(..))
    }
}

const impl From<u8> for Cluster<'_> {
    #[inline]
    fn from(value: u8) -> Self {
        debug_assert!(value.is_ascii());
        Self::from(value as char)
    }
}

const impl From<char> for Cluster<'_> {
    #[inline]
    fn from(value: char) -> Self {
        let mut bytes = [0u8; 4];
        let len = value.encode_utf8(&mut bytes).len();
        Self(Repr::Inline(bytes, len as u8))
    }
}

const impl<'a> From<&'a str> for Cluster<'a> {
    #[inline]
    fn from(value: &'a str) -> Self {
        Cluster(Repr::Extended(value))
    }
}

const impl<'a> From<&'a String> for Cluster<'a> {
    #[inline]
    fn from(value: &'a String) -> Self {
        // `value` derefs to `&str`, but writing `Self::from(value)` here selected
        // *this impl* and recursed until the stack ran out.
        Self::from(value.as_str())
    }
}

impl Deref for Cluster<'_> {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for Cluster<'_> {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for Cluster<'_> {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<[u8]> for Cluster<'_> {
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

// Equality and hashing are by *content*, never by representation: the same text
// materialised and borrowed must compare and hash alike, or a `Grapheme` key
// would depend on which side of the arena boundary it came from.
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

pub trait AsCluster {
    fn as_cluster(&self) -> Option<Cluster<'_>>;
}

impl AsCluster for char {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::from(*self))
    }
}

impl AsCluster for u8 {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::from(*self))
    }
}

impl AsCluster for &str {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::from(*self))
    }
}

impl AsCluster for Grapheme {
    /// The glyph's own text, when it has one without an arena.
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Grapheme::as_cluster(self)
    }
}

impl AsCluster for Option<Grapheme> {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        self.as_ref().map(AsCluster::as_cluster).unwrap_or(None)
    }
}

impl AsCluster for Result<Grapheme, GraphemeError> {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        self.as_ref().map(Grapheme::as_cluster).unwrap_or(None)
    }
}

impl<S: AsCluster + ?Sized> AsCluster for &S {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        (**self).as_cluster()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materialised_and_borrowed_agree() {
        let inline = Cluster::from('é');
        let borrowed = Cluster::from("é");
        assert!(inline.is_inline() && !borrowed.is_inline());
        assert_eq!(inline, borrowed, "equality is by content");
        assert_eq!(inline.as_str(), "é");
        assert_eq!(inline.as_bytes(), "é".as_bytes());
    }

    /// `From<&String>` used to spell `Self::from(value)`, which selected *itself*
    /// — deref coercion to `&str` never got a chance — and overflowed the stack.
    #[test]
    fn a_borrowed_string_borrows_its_str() {
        let owned = String::from("é");
        let borrowed = Cluster::from(&owned);

        assert!(!borrowed.is_inline());
        assert_eq!(borrowed, "é");
        assert_eq!(borrowed.as_str(), "é");
    }

    /// Materialising a scalar must reproduce `char::encode_utf8` exactly — this
    /// is the one piece of UTF-8 encoding the crate still does itself (into a
    /// stack buffer), and `as_str` resolves it with `from_utf8_unchecked`.
    #[test]
    fn materialising_agrees_with_std() {
        let interesting = ["\0", "a", "é", "ß", "中", "🎉", "\u{10FFFF}", "\u{FFFD}"];
        for text in interesting {
            for c in text.chars() {
                let mut expected = [0u8; 4];
                let expected = c.encode_utf8(&mut expected);
                assert_eq!(Cluster::from(c).as_str(), expected, "U+{:04X}", c as u32);
            }
        }
        // A wider sweep for the two- and three-byte boundaries.
        for code in 0u32..=0x2FFF {
            let Some(c) = char::from_u32(code) else {
                continue;
            };
            let mut expected = [0u8; 4];
            let expected = c.encode_utf8(&mut expected);
            assert_eq!(Cluster::from(c).as_str(), expected, "U+{code:04X}");
        }
    }

    #[test]
    fn four_byte_scalar_fits_inline() {
        let c = Cluster::from('🎉');
        assert_eq!(c.len(), 4);
        assert_eq!(c.as_str(), "🎉");
    }

    #[test]
    fn empty_is_empty() {
        assert!(Cluster::from("").is_empty());
        assert_eq!(Cluster::from("").as_bytes(), b"");
        assert_eq!(Cluster::from(" "), " ");
    }

    #[test]
    fn base_is_the_first_scalar() {
        assert_eq!(Cluster::from("e\u{0301}").first_char(), Some('e'));
        assert_eq!(Cluster::from("").first_char(), None);
    }

    #[test]
    fn derefs_to_str() {
        let c = Cluster::from("👍");
        assert!(c.starts_with('👍'));
        assert_eq!(&*c, "👍");
    }

    #[test]
    fn orders_by_content() {
        let mut all = vec![Cluster::from("b"), Cluster::from('a'), Cluster::from('b')];
        all.sort();
        assert_eq!(
            all.iter().map(Cluster::as_str).collect::<Vec<_>>(),
            ["a", "b", "b"]
        );
    }
}
