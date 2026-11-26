use super::super::{Category, Class, Cluster, GraphemeError};
use crate::{Classifiable, Source};
use std::fmt;
use std::str::FromStr;
use unicode_width::UnicodeWidthStr;

/// A four-byte handle standing in for one grapheme cluster.
///
/// A [`Cell`](crate::Cell) stores one of these instead of the text itself, which
/// is what keeps a cell at 16 bytes and makes layout, diffing, damage and
/// compositing pure `u32` work.
///
/// # Encoding
///
/// | bits | field |
/// |---|---|
/// | 31 | interned tag — set when the payload is an arena slot |
/// | 29..31 | display width, `0..=2` |
/// | 26..29 | [`Category`] |
/// | 0..26 | payload |
///
/// The payload is either a Unicode scalar (`char as u32`, at most 21 bits —
/// comfortably inside 26) or an index into an [`Arena`](crate::Arena). There is
/// no third case. In particular, *a scalar is not "at most 4 UTF-8 bytes"*:
/// `"e\u{0301}"` is 3 bytes and two scalars, so it interns. Packing four
/// arbitrary UTF-8 bytes would need all 32 bits and leave nowhere for the tags.
///
/// Width and class live in the handle so that [`width`](Self::display_width) and
/// [`class`](Self::category) are inherent, `const`, infallible and context-free.
/// The arena is needed only at the two boundaries: interning on the way in, and
/// [`Lookup::text`](crate::GraphemeContext::get) on the way out.
///
/// # Invariants
///
/// - **Width policy is frozen at mint time.** Changing [`classify`](crate::grapheme::category) means
///   rebuilding every arena and buffer. Width and class are *not* recomputed from text.
/// - **A handle carries no arena provenance.** There are no spare bits for one. A handle from arena
///   A resolved against arena B yields the wrong text, so a grapheme minted for one renderer must not
///   be handed to another. (Arena::insert checks this in debug builds.)
///
/// # Examples
///
/// ```
/// # use kosmos::{Arena, Grapheme, GraphemeContext, GraphemeContextMut};
/// // A scalar fits in the handle, no arena needed.
/// let grapheme = Grapheme::from('中');
/// assert_eq!(grapheme.display_width(), 2);
/// assert_eq!(grapheme.as_glyph().unwrap(), "中");
///
/// // Anything longer is interned.
/// let mut arena = Arena::new();
/// let family = arena.try_insert("👨\u{200D}👩").unwrap();
/// assert!(family.is_extended());
/// assert_eq!(arena.get(family).unwrap(), "👨\u{200D}👩");
/// ```
#[derive(Copy, Hash)]
#[derive_const(PartialEq, Clone, Eq)]
#[repr(transparent)]
pub struct Grapheme(u32);

impl Grapheme {
    /// Largest UTF-8 encoding a scalar grapheme can resolve to, in bytes.
    pub const MAX_LEN_UTF8: usize = char::MAX_LEN_UTF8;
    /// No text, one cell.
    pub const EMPTY: Self = Self::from_raw_parts(0, Class::new(0, Category::Whitespace));
    /// A continuation grapheme.
    pub const CONTINUATION: Self = Self::from_raw_parts(0, Class::new(0, Category::Continuation));
    /// U+FFFD REPLACEMENT CHARACTER, substituted where a grapheme cannot be
    /// minted. One cell wide, so a row's columns stay aligned.
    pub const REPLACEMENT: Self =
        Self::from_raw_parts('\u{FFFD}' as u32, Class::new(1, Category::Text));
    /// ' '
    pub const SPACE: Self = Self::from(b' ');

    const CLASS_MASK: u32 = 0b111;
    const CLASS_SHIFT: u32 = 26;

    /// Reconstruct a handle from [`to_u32`](Self::into_inner)'s output.
    ///
    /// Not validated: persistence is expected to give back what it was handed.
    #[inline]
    pub(crate) const fn from_u32(bits: u32) -> Self {
        Self(bits)
    }

    /// Assemble a scalar handle from an already-classified code point.
    ///
    /// `pub(crate)` on purpose: the invariant "the payload of a scalar grapheme is
    /// a Unicode scalar" is what lets [`text`](Self::as_glyph) and
    /// [`char`](Self::as_char) resolve without an arena, and a public constructor
    /// would let safe code break it.
    #[inline]
    pub(crate) const fn from_raw_parts(value: u32, class: Class) -> Self {
        Self(
            ((class.display_width() as u32) << Self::WIDTH_SHIFT)
                | ((class.category() as u32) << Self::CLASS_SHIFT)
                | (value & Self::PAYLOAD_MASK),
        )
    }

    /// Assemble an interned handle pointing at an arena slot.
    #[inline]
    pub(crate) const fn from_extended_raw_parts(value: u32, class: Class) -> Self {
        Self(Self::from_raw_parts(value, class).into_inner() | Self::INTERNED_TAG)
    }

    /// Any single [`Source`], when it needs no arena.
    ///
    /// # Panics
    ///
    /// If the source holds more than one scalar and so needs an arena.
    ///
    /// # Examples
    ///
    /// ```
    /// # use kosmos::Grapheme;
    /// assert_eq!(Grapheme::new('中'), Grapheme::from('中'));
    /// ```
    #[inline]
    #[track_caller]
    pub fn new(source: impl Source) -> Self {
        Self::try_new(source).expect("grapheme source that can be inlined")
    }

    /// Any single [`Source`], if it needs no arena.
    ///
    /// `None` is the routing answer, not a failure: the caller's next move is a
    /// context, e.g. [`Arena::intern`](crate::GraphemeContextMut::try_insert).
    #[inline]
    pub fn try_new(source: impl Source) -> Result<Grapheme, GraphemeError> {
        source.try_grapheme()
    }

    /// `true` when the payload is an arena slot.
    #[inline]
    #[must_use]
    pub const fn is_extended(&self) -> bool {
        !self.is_inline()
    }

    /// `true` when the payload is inline.
    #[inline]
    #[must_use]
    pub const fn is_inline(&self) -> bool {
        self.0 & Self::INTERNED_TAG == 0
    }

    /// `true` when this is the trailing cell of a width-2 grapheme.
    #[inline]
    #[must_use]
    pub const fn is_continuation(&self) -> bool {
        matches!(self.category(), Category::Continuation)
    }

    /// `true` when the grapheme is whitespace.
    #[inline]
    #[must_use]
    pub const fn is_whitespace(&self) -> bool {
        matches!(self.category(), Category::Whitespace)
    }

    /// `true` when the grapheme is a control character.
    #[inline]
    #[must_use]
    pub const fn is_control(&self) -> bool {
        matches!(self.category(), Category::Control)
    }

    /// `true` when the grapheme is empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self == &Self::EMPTY
    }

    /// `true` when the grapheme is blank.
    #[inline]
    #[must_use]
    pub const fn is_blank(&self) -> bool {
        self.display_width() == 0
    }
    /// Display width in cells, `0..=2`.
    ///
    /// This is the number of columns the terminal advances. A zero-width grapheme
    /// still occupies a cell — see [`cells`](Self::column_width).
    #[inline]
    #[must_use]
    pub const fn display_width(&self) -> u8 {
        ((self.0 >> Self::WIDTH_SHIFT) & Self::WIDTH_MASK) as u8
    }

    /// Columns this grapheme claims in the grid — [`width`](Self::display_width), but at
    /// least 1.
    ///
    /// Zero-width graphemes still sit in a cell, so this is what the buffer and the
    /// paint surfaces advance by.
    #[inline]
    #[must_use]
    pub const fn column_width(&self) -> u8 {
        if self.display_width() == 0 {
            1
        } else {
            self.display_width()
        }
    }

    /// The grapheme's [`Category`].
    #[inline]
    #[must_use]
    pub const fn category(&self) -> Category {
        Category::from_bits(((self.0 >> Self::CLASS_SHIFT) & Self::CLASS_MASK) as u8)
    }

    /// Returns the class of this grapheme.
    pub const fn class(&self) -> Class {
        Class::new(self.display_width(), self.category())
    }

    /// The scalar behind a scalar grapheme, or `None` when blank or interned.
    #[inline]
    #[must_use]
    pub const fn as_char(&self) -> Option<char> {
        if self.is_inline() {
            let value = self.value();

            if value == 0 {
                return None;
            }
            char::from_u32(value)
        } else {
            None
        }
    }

    /// The scalar behind a scalar grapheme, or `default` when blank or interned.
    #[inline]
    #[must_use]
    pub const fn as_char_or(&self, default: char) -> char {
        self.as_char().unwrap_or(default)
    }

    /// Resolve without an arena — succeeds for scalar graphemes only.
    ///
    /// [`BLANK`](Self::EMPTY) and [`CONTINUATION`](Self::CONTINUATION) resolve
    /// to the empty [`Cluster`], so writing the result emits nothing rather
    /// than a stray NUL.
    ///
    /// Takes `self` **by value** and returns `Grapheme<'static>`: the handle is
    /// a `Copy` `u32` and the result is materialised, so there is nothing to
    /// borrow. Declaring `&self` would tie the returned text to the handle,
    /// which is what stops a resolved grapheme from escaping a function that
    /// received its handle as a parameter.
    ///
    /// # Examples
    ///
    /// ```
    /// # use kosmos::Grapheme;
    /// assert_eq!(Grapheme::from('中').as_glyph().unwrap(), "中");
    /// assert_eq!(Grapheme::SPACE.as_glyph().unwrap(), " ");
    /// assert_eq!(Grapheme::CONTINUATION.as_glyph().unwrap(), "");
    /// ```
    #[inline]
    #[must_use]
    pub fn as_glyph(&self) -> Option<Cluster<'static>> {
        if self.is_inline() {
            let value = self.value();

            if value == 0 {
                return Some(Cluster::from(""));
            }

            char::from_u32(value).map(Cluster::from)
        } else {
            None
        }
    }

    /// [`text`](Self::as_glyph), falling back to `default` when the grapheme is
    /// interned and cannot be resolved without an arena.
    ///
    /// The only borrow in play is the fallback's, so `'a` comes from `default`
    /// alone — `'static` from [`text`](Self::as_glyph) is covariant and shortens to
    /// it.
    pub fn as_glyph_or<'a>(&self, default: impl Into<Cluster<'a>>) -> Cluster<'a> {
        self.as_glyph().unwrap_or_else(|| default.into())
    }

    /// The arena slot behind an interned grapheme, or `None` when scalar.
    #[inline]
    #[must_use]
    pub const fn as_slot(&self) -> Option<u32> {
        if self.is_inline() {
            None
        } else {
            Some(self.value())
        }
    }

    /// The raw handle bits.
    ///
    /// This is the wire/persistence form: pair it with [`from_u32`](Self::from_u32)
    /// to round-trip a handle you *already own*. It is not a constructor — the
    /// tag bits and the payload have to agree, and only the crate can mint a
    /// pair that does.
    #[inline]
    #[must_use]
    pub const fn into_inner(self) -> u32 {
        self.0
    }

    /// The raw 26-bit payload: a scalar value when scalar, a slot when interned.
    #[inline]
    pub(crate) const fn value(&self) -> u32 {
        self.0 & Self::PAYLOAD_MASK
    }

    /// The UTF-8 byte length of the scalar, or `None` for blank or interned
    /// graphemes.
    #[inline]
    #[must_use]
    pub const fn len_utf8(&self) -> Option<usize> {
        match self.as_char() {
            Some(c) => Some(c.len_utf8()),
            None => None,
        }
    }

    /// The trailing cell of a width-2 grapheme.
    ///
    /// Occupies a column, paints nothing, and is never produced by a
    /// [`Source`] — the buffer writes it.
    pub(crate) const INTERNED_TAG: u32 = 1 << 31;
    pub(crate) const PAYLOAD_MASK: u32 = (1 << 26) - 1;
    /// `' '`
    pub(crate) const WIDTH_MASK: u32 = 0b11;
    pub(crate) const WIDTH_SHIFT: u32 = 29;
}

impl From<char> for Grapheme {
    #[inline]
    fn from(value: char) -> Self {
        if value.is_ascii() {
            return Self::from(value as u8);
        }
        Self::from_raw_parts(value as u32, value.class())
    }
}

const impl From<u8> for Grapheme {
    #[inline]
    fn from(value: u8) -> Self {
        debug_assert!(value.is_ascii(), "Grapheme::from_ascii: byte is not ASCII");
        Self::from_raw_parts(value as u32, value.class())
    }
}
impl TryFrom<&str> for Grapheme {
    type Error = GraphemeError;

    /// A string, if it is a single scalar (or empty).
    ///
    /// Multi-scalar clusters need an arena — see
    /// [`Intern::intern`](crate::GraphemeContextMut::try_insert).
    #[inline]
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        // One ASCII byte is by far the most common cluster, and it needs no
        // UTF-8 decoding at all — the general arm below runs `chars().next()`
        // twice to establish what a length check already settles.
        if let [byte] = value.as_bytes()
            && byte.is_ascii()
        {
            return Ok(Self::from(*byte));
        }

        let mut chars = value.chars();
        match (chars.next(), chars.next()) {
            // empty string — a blank grapheme, not an error
            (None, None) => Ok(Self::EMPTY),
            // exactly one Unicode scalar value
            (Some(char), None) => Ok(Self::from(char)),
            // multiple scalars (including multi-scalar grapheme clusters)
            _ => Err(GraphemeError::RequiresContext),
        }
    }
}
impl TryFrom<String> for Grapheme {
    type Error = GraphemeError;

    /// A string, if it is a single scalar (or empty).
    ///
    /// Multi-scalar clusters need an arena — see
    /// [`Intern::intern`](crate::GraphemeContextMut::try_insert).
    #[inline]
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::try_from(value.as_str())
    }
}

impl TryFrom<Option<Grapheme>> for Grapheme {
    type Error = GraphemeError;
    fn try_from(value: Option<Grapheme>) -> Result<Self, Self::Error> {
        value.ok_or(GraphemeError::Empty)
    }
}
impl TryFrom<Result<Grapheme, GraphemeError>> for Grapheme {
    type Error = GraphemeError;
    fn try_from(value: Result<Grapheme, GraphemeError>) -> Result<Self, Self::Error> {
        value
    }
}
/// The `s.parse()` spelling of [`TryFrom<&str>`].
impl FromStr for Grapheme {
    type Err = GraphemeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

impl fmt::Debug for Grapheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The two constants named after emptiness print as themselves: their
        // payload is zero, so the generic arms below would render `BLANK` as
        // `Grapheme::Whitespace('\0')`, which reads like a real NUL cell.
        if self == &Self::EMPTY {
            return f.write_str("Grapheme::Blank");
        }
        if self == &Self::CONTINUATION {
            return f.write_str("Grapheme::Continuation");
        }

        let mut debug = f.debug_tuple(match self.category() {
            Category::Continuation => "Grapheme::Continuation",
            Category::Whitespace => "Grapheme::Whitespace",
            Category::Control => "Grapheme::Control",
            Category::Text => "Grapheme::Text",
            Category::Emoji => "Grapheme::Emoji",
            Category::Combining => "Grapheme::Combining",
        });

        if self.is_extended() {
            return debug.finish_non_exhaustive();
        }

        match self.as_slot() {
            Some(slot) => debug.field(&slot).finish(),
            // `char` is `None` for a scalar payload that isn't a scalar, which
            // only `from_u32` can build. Debug must not panic on it.
            None => match self.as_char() {
                Some(c) => debug.field(&c).finish(),
                None => debug.field(&self.value()).finish(),
            },
        }
    }
}

impl fmt::Display for Grapheme {
    /// Renders the grapheme's text when it can be resolved without an arena, and
    /// its slot otherwise.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_glyph() {
            Some(text) => f.write_str(text.as_str()),
            None => write!(f, "\u{FFFC}#{}", self.value()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContextMut};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧\u{200D}👦"; // 4 scalars + 3 ZWJ

    #[test]
    fn blank_and_continuation_are_blank() {
        for g in [Grapheme::EMPTY, Grapheme::CONTINUATION] {
            assert!(g.is_empty(), "{g:?}");
            assert!(g.is_inline());
            assert!(!g.is_extended());
        }
        assert!(Grapheme::CONTINUATION.is_continuation());
        assert!(!Grapheme::EMPTY.is_continuation());
        // Same payload, different handles — the class tag keeps them apart.
        assert_ne!(Grapheme::EMPTY, Grapheme::CONTINUATION);
    }

    #[test]
    fn space_is_not_blank() {
        assert!(!Grapheme::SPACE.is_empty());
        assert!(Grapheme::SPACE.is_whitespace());
        assert_eq!(Grapheme::SPACE.display_width(), 1);
    }

    #[test]
    fn nul_is_blank() {
        assert!(Grapheme::from('\0').is_empty());
    }

    #[test]
    fn scalar_graphemes_round_trip_without_an_arena() {
        for (s, width) in [("A", 1), ("é", 1), ("中", 2), ("🎉", 2), ("\x01", 0)] {
            let g = Grapheme::from_str(s).unwrap();
            assert!(g.is_inline(), "{s:?}");
            assert_eq!(g.display_width(), width, "{s:?}");
            assert_eq!(g.as_glyph().unwrap(), s, "{s:?}");
        }
    }

    #[test]
    fn a_multi_scalar_cluster_needs_an_arena() {
        // Three bytes, but two scalars — the payload holds a scalar, not bytes.
        assert_eq!(
            Grapheme::try_from("e\u{0301}"),
            Err(GraphemeError::RequiresContext)
        );
        assert_eq!(
            Grapheme::try_from(FAMILY),
            Err(GraphemeError::RequiresContext)
        );
    }

    #[test]
    fn an_empty_str_is_the_blank_grapheme() {
        assert_eq!(Grapheme::try_from("").unwrap(), Grapheme::EMPTY);
    }

    #[test]
    fn width_and_class_survive_the_payload() {
        // The regression that motivated the layout: tag bits must not be
        // readable as payload, and vice versa.
        let g = Grapheme::from('中');
        assert_eq!(g.value(), '中' as u32);
        assert_eq!(g.display_width(), 2);
        assert_eq!(g.category(), Category::Text);
        assert_eq!(g.as_char(), Some('中'));
    }

    #[test]
    fn interned_graphemes_keep_their_slot() {
        let g = Grapheme::from_extended_raw_parts(1234, Class::new(2, Category::Emoji));
        assert!(g.is_extended() && !g.is_empty());
        assert_eq!(g.as_slot(), Some(1234));
        assert_eq!(g.as_char(), None);
        assert_eq!(g.as_glyph(), None);
        assert_eq!(g.display_width(), 2);
        assert_eq!(g.category(), Category::Emoji);
    }

    #[test]
    fn interned_slot_zero_is_not_blank() {
        let g = Grapheme::from_extended_raw_parts(0, Class::new(2, Category::Emoji));
        assert!(!g.is_empty());
        assert_eq!(g.as_slot(), Some(0));
    }

    #[test]
    fn bits_round_trip() {
        let g = Grapheme::from('🎉');
        assert_eq!(Grapheme::from_u32(g.into_inner()), g);
    }

    #[test]
    fn debug_output() {
        assert_eq!(format!("{:?}", Grapheme::EMPTY), "Grapheme::Blank");
        assert_eq!(
            format!("{:?}", Grapheme::CONTINUATION),
            "Grapheme::Continuation"
        );
        assert!(format!("{:?}", Grapheme::new('Z')).contains('Z'));
    }

    #[test]
    fn display_resolves_scalars_and_names_slots() {
        assert_eq!(Grapheme::from('Z').to_string(), "Z");
        assert_eq!(
            Grapheme::from_extended_raw_parts(7, Class::new(2, Category::Emoji)).to_string(),
            "\u{FFFC}#7"
        );
    }

    #[test]
    fn soh_byte_is_stored_scalar() {
        // Unlike notcurses, SOH (0x01) needs no arena: the payload is a scalar
        // value, and control-ness lives in the class tag rather than the bytes.
        let g = Grapheme::new('\x01');
        assert!(g.is_inline() && !g.is_extended() && !g.is_empty());
        assert!(g.is_control());
        assert_eq!(g.display_width(), 0);
        assert_eq!(g.as_glyph().unwrap(), "\x01");
    }

    #[test]
    fn new_and_try_new_agree_with_who_needs_an_arena() {
        let mut arena = Arena::new();
        assert_eq!(
            Grapheme::try_new(FAMILY),
            Err(GraphemeError::RequiresContext)
        );
        let interned = arena.insert(FAMILY);
        assert_eq!(Grapheme::try_new(interned), Ok(interned));
        assert_eq!(Grapheme::new(interned), interned);
    }

    #[test]
    fn errors_with_the_offending_text() {
        assert_eq!(
            Grapheme::try_new(FAMILY),
            Err(GraphemeError::RequiresContext)
        );
    }

    #[test]
    fn text_or_falls_back() {
        assert_eq!(Grapheme::from('中').as_glyph_or("?"), "中");
        let interned = Grapheme::from_extended_raw_parts(0, Class::new(2, Category::Emoji));
        assert_eq!(interned.as_glyph_or("?"), "?");
    }
}
