use super::{Cluster, GraphemeCategory, GraphemeClassifier, GraphemeError};
use crate::{GraphemeContextMut, Source};
use std::fmt;

/// A compact grapheme cluster handle.
///
/// # Encoding
///
/// One `u32`, laid out so that width and class are readable without any
/// context at all:
///
/// | bits | field |
/// |---|---|
/// | 31 | extended tag — set when the payload is an arena slot |
/// | 29..31 | display width, `0..=2` |
/// | 26..29 | [`GraphemeCategory`] |
/// | 0..26 | payload |
///
/// **Inline** means the payload is a Unicode scalar (`char as u32`, at most 21
/// bits — comfortably inside 26). **Extended** means it is an index into an
/// [`Arena`](super::Arena). There is no third case: a cluster is one scalar or it is
/// interned. In particular *inline is not "≤4 UTF-8 bytes"* — `"e\u{0301}"` is
/// 3 bytes and two scalars, so it interns. Packing four arbitrary UTF-8 bytes
/// would need all 32 bits and leave nowhere for the tags.
///
/// The point of putting width and class in the handle is that
/// [`width`](Self::display_width) and [`class`](Self::category) are inherent, `const`,
/// infallible and context-free. Layout, diffing, damage and compositing are
/// then pure `u32` work; the arena is needed only at the two boundaries —
/// interning on the way in, [`Cluster`] resolution on the way out.
///
/// # Two accepted costs
///
/// - **Width policy is frozen at mint time.** Changing
///   [`GraphemeClassifier`](super::GraphemeClassifier) means rebuilding every
///   arena and buffer.
/// - **Handles carry no arena provenance.** A handle from one arena resolved
///   against another yields the wrong text. This is fine for one arena per
///   process, which is the design.
#[derive(Copy, Hash)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(transparent)]
pub struct Grapheme(u32);

impl Grapheme {
    const EXTENDED_TAG: u32 = 1 << 31;
    const WIDTH_SHIFT: u32 = 29;
    const WIDTH_MASK: u32 = 0b11;
    const CATEGORY_SHIFT: u32 = 26;
    const CATEGORY_MASK: u32 = 0b111;
    pub(crate) const PAYLOAD_MASK: u32 = (1 << 26) - 1;

    /// Largest UTF-8 encoding an inline grapheme can resolve to, in bytes.
    pub const MAX_LEN: usize = char::MAX_LEN_UTF8;

    /// No character, no width.
    pub const EMPTY: Self = Self::from_raw_parts(0, 0, GraphemeCategory::Whitespace);

    /// `' '`
    pub const SPACE: Self = Self::from_ascii(b' ');

    /// U+FFFD REPLACEMENT CHARACTER
    pub const REPLACEMENT: Self =
        Self::from_raw_parts('\u{FFFD}' as u32, 1, GraphemeCategory::Text);

    /// The trailing cell of a width-2 grapheme. Occupies a column, paints
    /// nothing, and is never produced by a [`Source`] — the buffer writes it.
    pub const CONTINUATION: Self = Self::from_raw_parts(0, 0, GraphemeCategory::Continuation);

    /// Assemble an inline handle from an already-classified scalar.
    ///
    /// Prefer [`from_char`](Self::from_char), which classifies for you. This is
    /// for the two const constants above and for `Arena`'s interning path.
    #[inline]
    pub const fn from_raw_parts(payload: u32, width: u8, class: GraphemeCategory) -> Self {
        debug_assert!(width <= 2);
        debug_assert!(payload <= Self::PAYLOAD_MASK);
        Self(
            ((width as u32) << Self::WIDTH_SHIFT)
                | ((class as u32) << Self::CATEGORY_SHIFT)
                | (payload & Self::PAYLOAD_MASK),
        )
    }

    /// Assemble an extended handle pointing at an arena slot.
    #[inline]
    pub const fn from_extended_raw_parts(slot: u32, width: u8, class: GraphemeCategory) -> Self {
        debug_assert!(width <= 2);
        debug_assert!(slot <= Self::PAYLOAD_MASK);
        Self(Self::EXTENDED_TAG | Self::from_raw_parts(slot, width, class).0)
    }

    /// Reconstruct a handle from its raw bits.
    ///
    /// These are *handle* bits, not text — see [`to_bits`](Self::to_bits).
    #[inline]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// An ASCII byte, classified in `const`.
    ///
    /// The classification comes from the classifier's `const` Latin-1 table,
    /// reached without its `LazyLock` — so there is exactly one copy of the ASCII
    /// policy, and it is resolved at compile time. It agrees with
    /// [`GraphemeClassifier::char`](super::GraphemeClassifier::char) by
    /// construction; `ascii_agrees_with_classify_char` pins the whole range.
    ///
    /// # Panics
    ///
    /// If `b` is not ASCII.
    #[inline]
    pub const fn from_ascii(b: u8) -> Self {
        assert!(b.is_ascii(), "Grapheme::from_ascii: byte is not ASCII");
        let (width, class) = GraphemeClassifier::ascii(b);
        Self::from_raw_parts(b as u32, width, class)
    }

    /// A single Unicode scalar. Always succeeds — every scalar is inline.
    #[inline]
    pub fn from_char(c: char) -> Self {
        if c.is_ascii() {
            return Self::from_ascii(c as u8);
        }
        let (width, class) = GraphemeClassifier::char(c);
        Self::from_raw_parts(c as u32, width, class)
    }

    /// A string, if it is a single scalar (or empty).
    ///
    /// Multi-scalar clusters need an arena — see
    /// [`Arena::try_insert`](super::Arena::try_insert).
    #[inline]
    pub fn try_from_str(str: &str) -> Result<Self, GraphemeError> {
        // One ASCII byte is by far the most common cluster, and it needs no
        // UTF-8 decoding at all — the general arm below runs `chars().next()`
        // twice to establish what a length check already settles.
        if let [byte] = str.as_bytes()
            && byte.is_ascii()
        {
            return Ok(Self::from_ascii(*byte));
        }

        let mut chars = str.chars();
        match (chars.next(), chars.next()) {
            // empty string — doc comment promises this is handled inline
            (None, None) => Ok(Self::EMPTY),
            // exactly one Unicode scalar value
            (Some(char), None) => Ok(Self::from_char(char)),
            // multiple scalars (incl. multi-scalar grapheme clusters) -> arena
            _ => Err(GraphemeError::AllocationRequested { len: str.len() }),
        }
    }

    /// Infallible [`try_from_str`](Self::try_from_str).
    ///
    /// # Panics
    ///
    /// If `s` holds more than one scalar.
    #[inline]
    // Deliberately named after `str::parse`'s fallible method rather than
    // implementing `FromStr`: this tier cannot fail, and `try_from_str` is the
    // twin that returns the error. `FromStr` would be a third spelling of the
    // same rule with a different failure mode.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match Self::try_from_str(s) {
            Ok(grapheme) => grapheme,
            Err(error) => {
                panic!("Grapheme::from_str: {s:?} needs an arena ({error}) — use Arena::insert")
            }
        }
    }
    /// Any [`Source`], if it needs no arena.
    ///
    /// Returns [`AllocationRequested`](GraphemeError::AllocationRequested) for
    /// sources that must intern.
    #[inline]
    pub fn try_inline(source: impl Source) -> Result<Self, GraphemeError> {
        source.try_inline()
    }

    /// Infallible [`try_inline`](Self::try_inline) — for literals, where the
    /// condition is obvious at the call site.
    ///
    /// # Panics
    ///
    /// If the source holds more than one scalar and so needs an arena.
    #[inline]
    pub fn inline(source: impl Source) -> Self {
        source.inline()
    }

    /// Any [`Source`], interning into `ctx` whatever cannot be inlined.
    ///
    /// This and [`try_inline`](Self::try_inline) are the two front doors for
    /// minting one handle; [`Graphemes`](crate::Graphemes) is the front door for
    /// minting many.
    #[inline]
    pub fn try_extended(
        source: impl Source,
        ctx: &mut impl GraphemeContextMut,
    ) -> Result<Self, GraphemeError> {
        source.try_extended(ctx)
    }

    /// [`try_extended`](Self::try_extended) with [`REPLACEMENT`](Self::REPLACEMENT)
    /// substituted for a cluster the context won't take.
    #[inline]
    pub fn extended(source: impl Source, ctx: &mut impl GraphemeContextMut) -> Self {
        source.extended(ctx)
    }

    /// `true` when the payload is a Unicode scalar rather than an arena slot.
    #[inline]
    pub const fn is_inline(self) -> bool {
        self.0 & Self::EXTENDED_TAG == 0
    }

    /// `true` when the payload is an arena slot.
    #[inline]
    pub const fn is_extended(self) -> bool {
        !self.is_inline()
    }

    /// `true` when there is nothing to paint.
    ///
    /// That is: an inline handle whose payload is zero — [`EMPTY`](Self::EMPTY),
    /// [`CONTINUATION`](Self::CONTINUATION), and `'\0'`. An extended handle is
    /// never empty; slot 0 is a real cluster.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.is_inline() && self.to_value() == 0
    }

    /// `true` when this is the trailing cell of a width-2 grapheme.
    #[inline]
    pub const fn is_continuation(self) -> bool {
        self.category() == GraphemeCategory::Continuation
    }

    /// `true` when the grapheme is whitespace.
    #[inline]
    pub const fn is_whitespace(self) -> bool {
        self.category() == GraphemeCategory::Whitespace
    }

    /// `true` when the grapheme is a control character.
    #[inline]
    pub const fn is_control(self) -> bool {
        self.category() == GraphemeCategory::Control
    }

    /// Display width in cells, `0..=2`.
    #[inline]
    pub const fn display_width(self) -> u8 {
        ((self.0 >> Self::WIDTH_SHIFT) & Self::WIDTH_MASK) as u8
    }

    /// Columns this grapheme occupies — [`width`](Self::display_width), but at least 1.
    ///
    /// Zero-width graphemes still sit in a cell.
    #[inline]
    pub const fn column_width(self) -> u8 {
        if self.display_width() == 0 {
            1
        } else {
            self.display_width()
        }
    }

    /// The grapheme's [`GraphemeCategory`].
    #[inline]
    pub const fn category(self) -> GraphemeCategory {
        GraphemeCategory::from((self.0 >> Self::CATEGORY_SHIFT) & Self::CATEGORY_MASK)
    }

    /// The scalar behind an inline handle, or `None` when empty or extended.
    #[inline]
    pub const fn as_char(self) -> Option<char> {
        if self.is_inline() {
            let value = self.to_value();

            if value == 0 {
                return None;
            }
            char::from_u32(value)
        } else {
            None
        }
    }
    /// Resolve without an arena — succeeds for inline handles only.
    ///
    /// [`EMPTY`](Self::EMPTY) and [`CONTINUATION`](Self::CONTINUATION) resolve
    /// to [`Cluster::EMPTY`], so writing the result emits nothing rather than a
    /// stray NUL.
    ///
    /// Takes `self` **by value** and returns `Cluster<'static>`: the handle is a
    /// `Copy` `u32` and the result is materialised, so there is nothing to
    /// borrow. Declaring `&self` would silently tie the returned text to the
    /// handle, which is what stops a resolved cluster from escaping a function
    /// that received its handle as a parameter.
    #[inline]
    pub const fn as_cluster(self) -> Option<Cluster<'static>> {
        if self.is_inline() {
            let value = self.to_value();

            if value == 0 {
                return Some(Cluster::EMPTY);
            }

            match char::from_u32(value) {
                Some(c) => Some(Cluster::from_char(c)),
                None => None,
            }
        } else {
            None
        }
    }

    /// [`as_cluster`](Self::as_cluster), falling back to `default` when the
    /// handle is extended and cannot be resolved without an arena.
    ///
    /// The only borrow in play is the fallback's, so `'a` comes from `default`
    /// alone — `'static` from [`as_cluster`](Self::as_cluster) is covariant and
    /// shortens to it.
    pub fn as_cluster_or<'a>(self, default: impl Into<Cluster<'a>>) -> Cluster<'a> {
        self.as_cluster().unwrap_or_else(|| default.into())
    }

    /// The arena slot behind an extended handle, or `None` when inline.
    #[inline]
    pub const fn as_slot(self) -> Option<u32> {
        if self.is_inline() {
            None
        } else {
            Some(self.to_value())
        }
    }

    /// The raw handle bits — for persistence and debugging, not for text.
    #[inline]
    pub const fn to_bits(self) -> u32 {
        self.0
    }

    /// The raw 26-bit value: a scalar when inline, a slot when extended.
    #[inline]
    pub const fn to_value(self) -> u32 {
        self.0 & Self::PAYLOAD_MASK
    }

    /// The UTF-8 byte length of the inline scalar, or `None` for empty or
    /// extended handles.
    #[inline]
    pub const fn len_utf8(self) -> Option<usize> {
        match self.as_char() {
            Some(c) => Some(c.len_utf8()),
            None => None,
        }
    }
}

impl fmt::Debug for Grapheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The two constants named after emptiness print as themselves: their
        // payload is zero, so the generic arms below would render `EMPTY` as
        // `Grapheme::Whitespace('\0')`, which reads like a real NUL cell.
        if self == &Self::EMPTY {
            return f.write_str("Grapheme::Empty");
        }
        if self == &Self::CONTINUATION {
            return f.write_str("Grapheme::Continuation");
        }

        let mut debug = f.debug_tuple(match self.category() {
            GraphemeCategory::Continuation => "Grapheme::Continuation",
            GraphemeCategory::Whitespace => "Grapheme::Whitespace",
            GraphemeCategory::Control => "Grapheme::Control",
            GraphemeCategory::Text => "Grapheme::Text",
            GraphemeCategory::Emoji => "Grapheme::Emoji",
            GraphemeCategory::Combining => "Grapheme::Combining",
        });

        match self.as_slot() {
            Some(slot) => debug.field(&slot).finish(),
            // `as_char` is `None` for an inline payload that isn't a scalar,
            // which only `from_raw_parts` can build. Debug must not panic on it.
            None => match self.as_char() {
                Some(c) => debug.field(&c).finish(),
                None => debug.field(&self.to_value()).finish(),
            },
        }
    }
}

const impl From<u8> for Grapheme {
    fn from(value: u8) -> Self {
        Self::from_ascii(value)
    }
}

impl From<char> for Grapheme {
    fn from(value: char) -> Self {
        Self::from_char(value)
    }
}

impl TryFrom<&str> for Grapheme {
    type Error = GraphemeError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from_str(value)
    }
}

/// The `s.parse()` spelling of [`try_from_str`](Grapheme::try_from_str).
///
/// The inherent [`from_str`](Grapheme::from_str) is the separate, panicking tier
/// for literals; this impl is the fallible one `parse` reaches for.
impl std::str::FromStr for Grapheme {
    type Err = GraphemeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from_str(s)
    }
}

impl PartialEq<&str> for Grapheme {
    fn eq(&self, other: &&str) -> bool {
        match self.as_cluster() {
            Some(cluster) => cluster == *other,
            None => false,
        }
    }
}

impl PartialEq<Grapheme> for &str {
    fn eq(&self, other: &Grapheme) -> bool {
        match other.as_cluster() {
            Some(cluster) => *self == cluster,
            None => false,
        }
    }
}
impl PartialEq<char> for Grapheme {
    fn eq(&self, other: &char) -> bool {
        self.as_char() == Some(*other)
    }
}

impl PartialEq<Grapheme> for char {
    fn eq(&self, other: &Grapheme) -> bool {
        PartialEq::eq(other, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧\u{200D}👦"; // 4 scalars + 3 ZWJ

    #[test]
    fn empty_and_continuation_are_empty() {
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
    fn space_is_not_empty() {
        assert!(!Grapheme::SPACE.is_empty());
        assert!(Grapheme::SPACE.is_whitespace());
        assert_eq!(Grapheme::SPACE.display_width(), 1);
    }

    #[test]
    fn nul_is_empty() {
        assert!(Grapheme::from_char('\0').is_empty());
    }

    #[test]
    fn inline_scalars_round_trip_without_an_arena() {
        for (s, width) in [("A", 1), ("é", 1), ("中", 2), ("🎉", 2), ("\x01", 0)] {
            let g = Grapheme::from_str(s);
            assert!(g.is_inline(), "{s:?}");
            assert_eq!(g.display_width(), width, "{s:?}");
            assert_eq!(g.as_cluster().unwrap(), s, "{s:?}");
        }
    }

    #[test]
    fn a_multi_scalar_cluster_is_not_inline() {
        // Three bytes, but two scalars — the payload holds a scalar, not bytes.
        assert!(matches!(
            Grapheme::try_from_str("e\u{0301}"),
            Err(GraphemeError::AllocationRequested { .. })
        ));
        assert!(matches!(
            Grapheme::try_from_str(FAMILY),
            Err(GraphemeError::AllocationRequested { .. })
        ));
    }

    #[test]
    fn an_empty_str_is_the_empty_grapheme() {
        assert_eq!(Grapheme::try_from_str("").unwrap(), Grapheme::EMPTY);
    }

    #[test]
    fn width_and_class_survive_the_payload() {
        // The regression that motivated the layout: tag bits must not be
        // readable as payload, and vice versa.
        let g = Grapheme::from_char('中');
        assert_eq!(g.to_value(), '中' as u32);
        assert_eq!(g.display_width(), 2);
        assert_eq!(g.category(), GraphemeCategory::Text);
        assert_eq!(g.as_char(), Some('中'));
    }

    #[test]
    fn extended_handles_keep_their_slot() {
        let g = Grapheme::from_extended_raw_parts(1234, 2, GraphemeCategory::Emoji);
        assert!(g.is_extended() && !g.is_empty());
        assert_eq!(g.as_slot(), Some(1234));
        assert_eq!(g.as_char(), None);
        assert_eq!(g.as_cluster(), None);
        assert_eq!(g.display_width(), 2);
        assert_eq!(g.category(), GraphemeCategory::Emoji);
    }

    #[test]
    fn extended_slot_zero_is_not_empty() {
        let g = Grapheme::from_extended_raw_parts(0, 2, GraphemeCategory::Emoji);
        assert!(!g.is_empty());
        assert_eq!(g.as_slot(), Some(0));
    }

    #[test]
    fn bits_round_trip() {
        let g = Grapheme::from_char('🎉');
        assert_eq!(Grapheme::from_bits(g.to_bits()), g);
    }

    #[test]
    fn debug_output() {
        assert_eq!(format!("{:?}", Grapheme::EMPTY), "Grapheme::Empty");
        assert_eq!(
            format!("{:?}", Grapheme::CONTINUATION),
            "Grapheme::Continuation"
        );
        assert!(format!("{:?}", Grapheme::inline('Z')).contains('Z'));
    }

    #[test]
    fn soh_byte_is_stored_inline() {
        // Unlike notcurses, SOH (0x01) needs no arena: the payload is a scalar
        // value, and control-ness lives in the class tag rather than the bytes.
        let g = Grapheme::inline('\x01');
        assert!(g.is_inline() && !g.is_extended() && !g.is_empty());
        assert!(g.is_control());
        assert_eq!(g.display_width(), 0);
        assert_eq!(g.as_cluster().unwrap(), "\x01");
    }
}
