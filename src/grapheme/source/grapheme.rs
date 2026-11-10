use std::fmt;
use std::str::FromStr;
use unicode_width::UnicodeWidthStr;
use super::super::{Category, Glyph, InternError, Class};
use crate::{Classify, Source};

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
/// Width and class live in the handle so that [`width`](Self::width) and
/// [`class`](Self::category) are inherent, `const`, infallible and context-free.
/// The arena is needed only at the two boundaries: interning on the way in, and
/// [`Lookup::text`](crate::GraphemeContext::get) on the way out.
///
/// # Invariants
///
/// - **Width policy is frozen at mint time.** Changing [`classify`](crate::grapheme::category) means
///   rebuilding every arena and buffer. Width and class are *not* recomputed from text.
/// - **A handle carries no arena provenance.** There are no spare bits for one. A handle from arena
///   A resolved against arena B yields the wrong text, so a glyph minted for one renderer must not
///   be handed to another. (Arena::insert checks this in debug builds.)
///
/// # Examples
///
/// ```
/// # use kosmos::{Arena, Grapheme, GraphemeContext};
/// // A scalar fits in the handle, no arena needed.
/// let glyph = Grapheme::from('中');
/// assert_eq!(glyph.width(), 2);
/// assert_eq!(glyph.glyph().unwrap(), "中");
///
/// // Anything longer is interned.
/// let mut arena = Arena::new();
/// let family = arena.insert("👨\u{200D}👩");
/// assert!(family.is_stored());
/// assert_eq!(arena.get(family).unwrap(), "👨\u{200D}👩");
/// ```
#[derive(Copy, Clone, Hash, PartialEq, Eq)]
#[repr(transparent)]
pub struct Grapheme(u32);

impl Grapheme {
    /// No text, one cell.
    ///
    /// What an empty string mints to. Occupies a column like a space but
    /// resolves to no bytes, so writing it emits nothing.
    pub const BLANK: Self = Self::from_raw_parts(0, Class::new(0, Category::Whitespace));
    const CLASS_MASK: u32 = 0b111;
    const CLASS_SHIFT: u32 = 26;
    /// The trailing cell of a width-2 glyph.
    ///
    /// Occupies a column, paints nothing, and is never produced by a
    /// [`Source`] — the buffer writes it.
    pub const CONTINUATION: Self = Self::from_raw_parts(0, Class::new(0, Category::Continuation));
    const INTERNED_TAG: u32 = 1 << 31;
    /// Largest UTF-8 encoding a scalar glyph can resolve to, in bytes.
    pub const MAX_INLINE_BYTES: usize = char::MAX_LEN_UTF8;
    pub(crate) const PAYLOAD_MASK: u32 = (1 << 26) - 1;
    /// U+FFFD REPLACEMENT CHARACTER, substituted where a cluster cannot be
    /// minted. One cell wide, so a row's columns stay aligned.
    pub const REPLACEMENT: Self = Self::from_raw_parts('\u{FFFD}' as u32, Class::new(1, Category::Text));
    /// `' '`
    pub const SPACE: Self = Self::from_ascii(b' ');
    const WIDTH_MASK: u32 = 0b11;
    const WIDTH_SHIFT: u32 = 29;

    /// Assemble a scalar handle from an already-classified code point.
    ///
    /// `pub(crate)` on purpose: the invariant "the payload of a scalar glyph is
    /// a Unicode scalar" is what lets [`text`](Self::glyph) and
    /// [`char`](Self::char) resolve without an arena, and a public constructor
    /// would let safe code break it.
    #[inline]
    pub(crate) const fn from_raw_parts(payload: u32, classification: Class) -> Self {
        debug_assert!(payload <= Self::PAYLOAD_MASK);
        Self(
            ((classification.width() as u32) << Self::WIDTH_SHIFT)
                | ((classification.category() as u32) << Self::CLASS_SHIFT)
                | (payload & Self::PAYLOAD_MASK),
        )
    }

    /// Assemble an interned handle pointing at an arena slot.
    #[inline]
    pub(crate) const fn stored(slot: u32, classification: Class) -> Self {
        debug_assert!(slot <= Self::PAYLOAD_MASK);
        Self(Self::INTERNED_TAG | Self::from_raw_parts(slot, classification).0)
    }

    /// An ASCII byte, classified in `const`.
    ///
    /// The classification comes from the classifier's `const` Latin-1 table,
    /// reached without its `LazyLock` — so there is exactly one copy of the
    /// ASCII policy and it is resolved at compile time.
    ///
    /// # Panics
    ///
    /// If `b` is not ASCII.
    #[inline]
    pub const fn from_ascii(b: u8) -> Self {
        assert!(b.is_ascii(), "Grapheme::from_ascii: byte is not ASCII");
        Self::from_raw_parts(b as u32, b.classify())
    }

    /// A single Unicode scalar. Always succeeds — every scalar fits inline.
    #[inline]
    pub fn from_char(c: char) -> Self {
        if c.is_ascii() {
            return Self::from_ascii(c as u8);
        }
        Self::from_raw_parts(c as u32, c.classify())
    }

    /// Any single [`Source`], when it needs no arena.
    ///
    /// # Panics
    ///
    /// If the source holds more than one scalar and so needs an arena. This is
    /// the one exact tier that cannot substitute: with no context to intern
    /// into, there is no handle that means "this text", and silently returning
    /// [`REPLACEMENT`](Self::REPLACEMENT) from a method whose contract is
    /// exactness would hide the mistake at the call site. Reach for
    /// [`Arena::insert`](crate::Arena::insert) when substitution is acceptable,
    /// or [`try_new`](Self::try_new) to handle it yourself.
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
        if let Some(glyph) = source.try_grapheme() {
            return glyph;
        }
        let text = source.glyph();
        let text = text.as_ref().map_or("<none>", Glyph::as_str);
        panic!("Grapheme::new: {text:?} is more than one scalar — intern it with Arena::insert")
    }

    /// Any single [`Source`], if it needs no arena.
    ///
    /// `None` is the routing answer, not a failure: the caller's next move is a
    /// context, e.g. [`Arena::intern`](crate::GraphemeContextMut::store).
    #[inline]
    pub fn try_new(source: impl Source) -> Option<Self> {
        source.try_grapheme()
    }

    /// `true` when the payload is a Unicode scalar rather than an arena slot.
    #[inline]
    #[must_use]
    pub const fn is_scalar(self) -> bool {
        self.0 & Self::INTERNED_TAG == 0
    }

    /// `true` when the payload is an arena slot.
    #[inline]
    #[must_use]
    pub const fn is_stored(self) -> bool {
        !self.is_scalar()
    }

    /// `true` when the payload is inline.
    #[inline]
    #[must_use]
    pub const fn is_inline(self) -> bool {
        !self.is_stored()
    }

    /// `true` when the glyph has no text.
    ///
    /// That is: a scalar handle whose payload is zero — [`BLANK`](Self::BLANK),
    /// [`CONTINUATION`](Self::CONTINUATION), and `'\0'`. An interned handle is
    /// never blank; slot 0 is a real cluster.
    #[inline]
    #[must_use]
    pub const fn is_blank(self) -> bool {
        self.is_scalar() && self.payload() == 0
    }

    /// `true` when this is the trailing cell of a width-2 glyph.
    #[inline]
    #[must_use]
    pub const fn is_continuation(self) -> bool {
        matches!(self.category(), Category::Continuation)
    }

    /// `true` when the glyph is whitespace.
    #[inline]
    #[must_use]
    pub const fn is_whitespace(self) -> bool {
        matches!(self.category(), Category::Whitespace)
    }

    /// `true` when the glyph is a control character.
    #[inline]
    #[must_use]
    pub const fn is_control(self) -> bool {
        matches!(self.category(), Category::Control)
    }

    /// Display width in cells, `0..=2`.
    ///
    /// This is the number of columns the terminal advances. A zero-width glyph
    /// still occupies a cell — see [`cells`](Self::column_width).
    #[inline]
    #[must_use]
    pub const fn width(self) -> u8 {
        ((self.0 >> Self::WIDTH_SHIFT) & Self::WIDTH_MASK) as u8
    }

    /// Columns this glyph claims in the grid — [`width`](Self::width), but at
    /// least 1.
    ///
    /// Zero-width glyphs still sit in a cell, so this is what the buffer and the
    /// paint surfaces advance by.
    #[inline]
    #[must_use]
    pub const fn column_width(self) -> u8 {
        if self.width() == 0 { 1 } else { self.width() }
    }

    /// The glyph's [`Category`].
    #[inline]
    #[must_use]
    pub const fn category(self) -> Category {
        Category::from_bits(((self.0 >> Self::CLASS_SHIFT) & Self::CLASS_MASK) as u8)
    }

    /// The scalar behind a scalar glyph, or `None` when blank or interned.
    #[inline]
    #[must_use]
    pub const fn char(self) -> Option<char> {
        if self.is_scalar() {
            let value = self.payload();

            if value == 0 {
                return None;
            }
            char::from_u32(value)
        } else {
            None
        }
    }

    /// Resolve without an arena — succeeds for scalar glyphs only.
    ///
    /// [`BLANK`](Self::BLANK) and [`CONTINUATION`](Self::CONTINUATION) resolve
    /// to the empty [`Glyph`], so writing the result emits nothing rather
    /// than a stray NUL.
    ///
    /// Takes `self` **by value** and returns `Grapheme<'static>`: the handle is
    /// a `Copy` `u32` and the result is materialised, so there is nothing to
    /// borrow. Declaring `&self` would tie the returned text to the handle,
    /// which is what stops a resolved glyph from escaping a function that
    /// received its handle as a parameter.
    ///
    /// # Examples
    ///
    /// ```
    /// # use kosmos::Grapheme;
    /// assert_eq!(Grapheme::from('中').glyph().unwrap(), "中");
    /// assert_eq!(Grapheme::SPACE.glyph().unwrap(), " ");
    /// assert_eq!(Grapheme::CONTINUATION.glyph().unwrap(), "");
    /// ```
    #[inline]
    #[must_use]
    pub fn glyph(self) -> Option<Glyph<'static>> {
        if self.is_scalar() {
            let value = self.payload();

            if value == 0 {
                return Some(Glyph::from_str(""));
            }

            char::from_u32(value).map(Glyph::from)
        } else {
            None
        }
    }

    /// [`text`](Self::glyph), falling back to `default` when the glyph is
    /// interned and cannot be resolved without an arena.
    ///
    /// The only borrow in play is the fallback's, so `'a` comes from `default`
    /// alone — `'static` from [`text`](Self::glyph) is covariant and shortens to
    /// it.
    pub fn glyph_or<'a>(self, default: impl Into<Glyph<'a>>) -> Glyph<'a> {
        self.glyph().unwrap_or_else(|| default.into())
    }

    /// The arena slot behind an interned glyph, or `None` when scalar.
    #[inline]
    #[must_use]
    pub const fn slot(self) -> Option<u32> {
        if self.is_scalar() {
            None
        } else {
            Some(self.payload())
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
    pub const fn to_u32(self) -> u32 {
        self.0
    }

    /// Reconstruct a handle from [`to_u32`](Self::to_u32)'s output.
    ///
    /// Not validated: persistence is expected to give back what it was handed.
    #[inline]
    pub const fn from_u32(bits: u32) -> Self {
        Self(bits)
    }

    /// The raw 26-bit payload: a scalar value when scalar, a slot when interned.
    #[inline]
    pub(crate) const fn payload(self) -> u32 {
        self.0 & Self::PAYLOAD_MASK
    }

    /// The UTF-8 byte length of the scalar, or `None` for blank or interned
    /// glyphs.
    #[inline]
    #[must_use]
    pub const fn len_utf8(self) -> Option<usize> {
        match self.char() {
            Some(c) => Some(c.len_utf8()),
            None => None,
        }
    }
}

impl From<char> for Grapheme {
    #[inline]
    fn from(value: char) -> Self {
        Self::from_char(value)
    }
}

impl From<u8> for Grapheme {
    /// # Panics
    ///
    /// If `value` is not ASCII — a lone byte is not UTF-8, and silently
    /// promoting it to Latin-1 would make one source classify two ways.
    #[inline]
    fn from(value: u8) -> Self {
        Self::from_ascii(value)
    }
}

impl TryFrom<&str> for Grapheme {
    type Error = InternError;

    /// A string, if it is a single scalar (or empty).
    ///
    /// Multi-scalar clusters need an arena — see
    /// [`Intern::intern`](crate::GraphemeContextMut::store).
    #[inline]
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        // One ASCII byte is by far the most common cluster, and it needs no
        // UTF-8 decoding at all — the general arm below runs `chars().next()`
        // twice to establish what a length check already settles.
        if let [byte] = value.as_bytes()
            && byte.is_ascii()
        {
            return Ok(Self::from_ascii(*byte));
        }

        let mut chars = value.chars();
        match (chars.next(), chars.next()) {
            // empty string — a blank glyph, not an error
            (None, None) => Ok(Self::BLANK),
            // exactly one Unicode scalar value
            (Some(char), None) => Ok(Self::from_char(char)),
            // multiple scalars (including multi-scalar grapheme clusters)
            _ => Err(InternError::NeedsArena),
        }
    }
}

/// The `s.parse()` spelling of [`TryFrom<&str>`].
impl FromStr for Grapheme {
    type Err = InternError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

impl fmt::Debug for Grapheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The two constants named after emptiness print as themselves: their
        // payload is zero, so the generic arms below would render `BLANK` as
        // `Grapheme::Whitespace('\0')`, which reads like a real NUL cell.
        if self == &Self::BLANK {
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


        if self.is_stored() {
            return debug.finish_non_exhaustive();
        }

        match self.slot() {
            Some(slot) => debug.field(&slot).finish(),
            // `char` is `None` for a scalar payload that isn't a scalar, which
            // only `from_u32` can build. Debug must not panic on it.
            None => {
                match self.char() {
                    Some(c) => debug.field(&c).finish(),
                    None => debug.field(&self.payload()).finish(),
                }
            }
        }
    }
}

impl fmt::Display for Grapheme {
    /// Renders the glyph's text when it can be resolved without an arena, and
    /// its slot otherwise.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.glyph() {
            Some(text) => f.write_str(text.as_str()),
            None => write!(f, "\u{FFFC}#{}", self.payload()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Arena;

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧\u{200D}👦"; // 4 scalars + 3 ZWJ

    #[test]
    fn blank_and_continuation_are_blank() {
        for g in [Grapheme::BLANK, Grapheme::CONTINUATION] {
            assert!(g.is_blank(), "{g:?}");
            assert!(g.is_scalar());
            assert!(!g.is_stored());
        }
        assert!(Grapheme::CONTINUATION.is_continuation());
        assert!(!Grapheme::BLANK.is_continuation());
        // Same payload, different handles — the class tag keeps them apart.
        assert_ne!(Grapheme::BLANK, Grapheme::CONTINUATION);
    }

    #[test]
    fn space_is_not_blank() {
        assert!(!Grapheme::SPACE.is_blank());
        assert!(Grapheme::SPACE.is_whitespace());
        assert_eq!(Grapheme::SPACE.width(), 1);
    }

    #[test]
    fn nul_is_blank() {
        assert!(Grapheme::from_char('\0').is_blank());
    }

    #[test]
    fn scalar_glyphs_round_trip_without_an_arena() {
        for (s, width) in [("A", 1), ("é", 1), ("中", 2), ("🎉", 2), ("\x01", 0)] {
            let g = Grapheme::from_str(s).unwrap();
            assert!(g.is_scalar(), "{s:?}");
            assert_eq!(g.width(), width, "{s:?}");
            assert_eq!(g.glyph().unwrap(), s, "{s:?}");
        }
    }

    #[test]
    fn a_multi_scalar_cluster_needs_an_arena() {
        // Three bytes, but two scalars — the payload holds a scalar, not bytes.
        assert_eq!(Grapheme::try_from("e\u{0301}"), Err(InternError::NeedsArena));
        assert_eq!(Grapheme::try_from(FAMILY), Err(InternError::NeedsArena));
    }

    #[test]
    fn an_empty_str_is_the_blank_glyph() {
        assert_eq!(Grapheme::try_from("").unwrap(), Grapheme::BLANK);
    }

    #[test]
    fn width_and_class_survive_the_payload() {
        // The regression that motivated the layout: tag bits must not be
        // readable as payload, and vice versa.
        let g = Grapheme::from_char('中');
        assert_eq!(g.payload(), '中' as u32);
        assert_eq!(g.width(), 2);
        assert_eq!(g.category(), Category::Text);
        assert_eq!(g.char(), Some('中'));
    }

    #[test]
    fn interned_glyphs_keep_their_slot() {
        let g = Grapheme::stored(1234, Class::new(2, Category::Emoji));
        assert!(g.is_stored() && !g.is_blank());
        assert_eq!(g.slot(), Some(1234));
        assert_eq!(g.char(), None);
        assert_eq!(g.glyph(), None);
        assert_eq!(g.width(), 2);
        assert_eq!(g.category(), Category::Emoji);
    }

    #[test]
    fn interned_slot_zero_is_not_blank() {
        let g = Grapheme::stored(0, Class::new(2, Category::Emoji));
        assert!(!g.is_blank());
        assert_eq!(g.slot(), Some(0));
    }

    #[test]
    fn bits_round_trip() {
        let g = Grapheme::from_char('🎉');
        assert_eq!(Grapheme::from_u32(g.to_u32()), g);
    }

    #[test]
    fn debug_output() {
        assert_eq!(format!("{:?}", Grapheme::BLANK), "Grapheme::Blank");
        assert_eq!(format!("{:?}", Grapheme::CONTINUATION), "Grapheme::Continuation");
        assert!(format!("{:?}", Grapheme::new('Z')).contains('Z'));
    }

    #[test]
    fn display_resolves_scalars_and_names_slots() {
        assert_eq!(Grapheme::from_char('Z').to_string(), "Z");
        assert_eq!(
            Grapheme::stored(7, Class::new(2, Category::Emoji)).to_string(),
            "\u{FFFC}#7"
        );
    }

    #[test]
    fn soh_byte_is_stored_scalar() {
        // Unlike notcurses, SOH (0x01) needs no arena: the payload is a scalar
        // value, and control-ness lives in the class tag rather than the bytes.
        let g = Grapheme::new('\x01');
        assert!(g.is_scalar() && !g.is_stored() && !g.is_blank());
        assert!(g.is_control());
        assert_eq!(g.width(), 0);
        assert_eq!(g.glyph().unwrap(), "\x01");
    }

    #[test]
    fn new_and_try_new_agree_with_who_needs_an_arena() {
        let mut arena = Arena::new();
        assert_eq!(Grapheme::try_new(FAMILY), None);
        let interned = arena.insert(FAMILY);
        assert_eq!(Grapheme::try_new(interned), Some(interned));
        assert_eq!(Grapheme::new(interned), interned);
    }

    #[test]
    #[should_panic(expected = "is more than one scalar")]
    fn new_panics_with_the_offending_text() {
        let _ = Grapheme::new(FAMILY);
    }

    #[test]
    fn text_or_falls_back() {
        assert_eq!(Grapheme::from_char('中').glyph_or("?"), "中");
        let interned = Grapheme::stored(0, Class::new(2, Category::Emoji));
        assert_eq!(interned.glyph_or("?"), "?");
    }
}
