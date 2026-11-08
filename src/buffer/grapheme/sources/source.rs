//! [`Source`] — the "this is exactly one grapheme" input seam.
//!
//! One enum, one conversion trait. Every source-side *policy* — classification,
//! control-ness, the inline-or-intern decision — lives on the enum, written
//! once. [`Source`] only converts, so a new input type cannot get the
//! policy subtly wrong; it can only convert wrong, which is loud.
//!
//! The predecessor was a `Source` *trait* that restated the policy once per
//! input type. It drifted twice (`char` and `&str` disagreeing about whether
//! `'\n'` was whitespace or a control), and since handle equality *is* text
//! equality, drift there silently broke cell diffing.

use super::super::GraphemeClassifier;
use crate::{Cluster, Grapheme, GraphemeCategory, GraphemeContextMut, GraphemeError};

/// A source of exactly one grapheme: anything that can be turned into a
/// single [`Grapheme`] handle — a `char`, an ASCII `u8`, a string holding one
/// cluster, or a handle passed straight through.
pub trait Source {
    /// The source's text, if it has any to borrow or materialise.
    fn as_cluster(&self) -> Option<Cluster<'_>>;

    /// The source's display width (cells, `0..=2`) and [`GraphemeCategory`].
    ///
    /// Every implementation routes this to
    /// [`GraphemeClassifier`](crate::GraphemeClassifier) — the policy is
    /// written once, and equal text must classify equally.
    fn classify(&self) -> (u8, GraphemeCategory);

    /// The source's [`GraphemeCategory`].
    #[inline]
    fn class(&self) -> GraphemeCategory {
        self.classify().1
    }

    /// Display width in terminal cells, `0..=2`.
    ///
    /// Spelled `display_width` rather than `width` so it can never be ambiguous
    /// with [`UnicodeWidthStr::width`](unicode_width::UnicodeWidthStr::width),
    /// which is in scope wherever text is measured and answers a subtly
    /// different question.
    #[inline]
    fn display_width(&self) -> u8 {
        self.classify().0
    }
    /// Columns the grapheme occupies — [`display_width`](Self::display_width),
    /// but at least 1.
    #[inline]
    fn column_width(&self) -> u8 {
        self.display_width().max(1)
    }

    /// `true` when the source's grapheme is a control character.
    fn is_control(&self) -> bool;

    /// The source's length in UTF-8 bytes.
    fn len_utf8(&self) -> usize;

    /// `true` when the source holds no text at all.
    fn is_empty(&self) -> bool {
        self.len_utf8() == 0
    }

    /// Mint a handle without a context — fails when the source needs an arena.
    fn try_inline(&self) -> Result<Grapheme, GraphemeError>;

    /// Mint a handle, interning into `ctx` when the source cannot be inlined.
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError>;

    /// Infallible [`try_inline`](Self::try_inline), for literals where the
    /// caller can see the source is a single scalar.
    ///
    /// # Panics
    ///
    /// If the source holds more than one scalar and so needs an arena. This is
    /// the one lossless tier that *cannot* substitute: with no context to
    /// intern into there is no handle that means "this text", and silently
    /// returning [`REPLACEMENT`](Grapheme::REPLACEMENT) from a method whose
    /// whole contract is exactness would hide the mistake at the call site.
    /// Reach for [`extended`](Self::extended) when substitution is acceptable.
    #[inline]
    fn inline(&self) -> Grapheme {
        self.try_inline()
            .unwrap_or_else(|error| panic!("Source::inline: needs an arena: {error}"))
    }

    /// [`try_extended`](Self::try_extended) with
    /// [`REPLACEMENT`](Grapheme::REPLACEMENT) substituted for a cluster `ctx`
    /// will not take.
    ///
    /// Lossy rather than panicking, and deliberately asymmetric with
    /// [`inline`](Self::inline): a full context is the normal case, so a
    /// refusal here is a capacity condition (an oversized cluster, a
    /// [`Null`](crate::Inline) context) rather than a call-site mistake — and
    /// `REPLACEMENT` is one cell wide, so the row's columns stay aligned where
    /// dropping the cluster would shift every later one left.
    #[inline]
    fn extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Grapheme {
        self.try_extended(ctx).unwrap_or(Grapheme::REPLACEMENT)
    }
}
// `char::is_control` and `char::len_utf8` are written with their type named, not
// as `Self::`, so they cannot be confused with this trait's own methods.
#[allow(clippy::use_self)]
impl Source for char {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::new(*self))
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeCategory) {
        GraphemeClassifier::char(*self)
    }

    #[inline]
    fn is_control(&self) -> bool {
        char::is_control(*self)
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        char::len_utf8(*self)
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from_char(*self))
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        _ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        self.try_inline()
    }
}

// A `u8` source is an ASCII byte. Anything above `0x7F` is rejected rather than
// reinterpreted as Latin-1, matching `Cluster`'s `u8` conversion and
// `Grapheme::from_ascii` — a lone byte is not valid UTF-8, and silently
// promoting it to `char` would make one source classify two ways. Everything
// that mints or classifies asserts; `is_control` and `len_utf8` stay total.
impl Source for u8 {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::new(*self))
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeCategory) {
        // `GraphemeClassifier::ascii` only debug-asserts ASCII; assert here so
        // every value-producing method on a `u8` rejects the same inputs.
        assert!(self.is_ascii(), "Source for u8: byte is not ASCII");
        GraphemeClassifier::ascii(*self)
    }

    #[inline]
    fn is_control(&self) -> bool {
        self.is_ascii_control()
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        1
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from_ascii(*self))
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        _ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        self.try_inline()
    }
}
impl Source for str {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::new(self))
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeCategory) {
        GraphemeClassifier::str(self)
    }

    /// Only the **base** scalar decides.
    ///
    /// A cluster is one grapheme, and a control is always a cluster of its own,
    /// so nothing after the base can make one — `"e\u{0301}"` is not a control
    /// because of its combining mark. Scanning the whole cluster was both wrong
    /// on that count and O(cluster) on the hottest filter in the crate; this is
    /// O(1). An empty cluster paints nothing, so it answers `true`.
    #[inline]
    fn is_control(&self) -> bool {
        self.chars().next().is_none_or(char::is_control)
    }
    #[inline]
    fn len_utf8(&self) -> usize {
        self.len()
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Grapheme::try_from_str(self)
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        self.try_inline().or_else(|error| match error {
            GraphemeError::AllocationRequested { .. } => ctx.try_intern(self),
            _ => Err(error),
        })
    }
}
// `str::` rather than `Self::`: `Self` is `String`, whose `Source` impl *is*
// this one, so the shorthand would recurse.
#[allow(clippy::use_self)]
impl Source for String {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        str::as_cluster(self)
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeCategory) {
        str::classify(self)
    }

    #[inline]
    fn is_control(&self) -> bool {
        str::is_control(self)
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        str::len_utf8(self)
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        str::try_inline(self)
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        str::try_extended(self, ctx)
    }
}
// Every call below is spelled `Grapheme::…` rather than `Self::…` on purpose;
// see `classify`'s note. `Self::` would be resolved against this trait's by-ref
// methods, which is exactly the recursion the note describes.
#[allow(clippy::use_self)]
impl Source for Grapheme {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Grapheme::as_cluster(*self)
    }

    /// The handle already carries both answers; read the tag bits back rather
    /// than re-derive from the payload (an extended handle has no scalar to
    /// re-derive *from*).
    ///
    /// Both calls are spelled as fully-qualified inherent calls on purpose.
    /// `self` is a `&Grapheme` here, and the trait's own provided
    /// `class`/`display_width` take `&self` — so they match *by value* at the
    /// first autoderef step and beat the inherent by-value methods, which need
    /// a deref to apply. Written `self.class()`, this method called
    /// `AsSource::class`, which calls `classify`: unbounded recursion, and a
    /// stack overflow for every `Grapheme` fed back in as a source.
    #[inline]
    fn classify(&self) -> (u8, GraphemeCategory) {
        (Grapheme::display_width(*self), Grapheme::category(*self))
    }
    #[inline]
    fn display_width(&self) -> u8 {
        Grapheme::display_width(*self)
    }

    #[inline]
    fn column_width(&self) -> u8 {
        Grapheme::column_width(*self)
    }

    #[inline]
    fn is_control(&self) -> bool {
        Grapheme::is_control(*self)
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        Grapheme::len_utf8(*self).unwrap_or(0)
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Ok(*self)
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        _ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        Ok(*self)
    }
}
impl Source for Cluster<'_> {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(*self)
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeCategory) {
        <str as Source>::classify(self.as_str())
    }

    #[inline]
    fn is_control(&self) -> bool {
        <str as Source>::is_control(self.as_str())
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        <str as Source>::len_utf8(self.as_str())
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        <str as Source>::try_inline(self.as_str())
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        <str as Source>::try_extended(self.as_str(), ctx)
    }
}
impl<S: Source + ?Sized> Source for &S {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        (**self).as_cluster()
    }
    #[inline]
    fn classify(&self) -> (u8, GraphemeCategory) {
        (**self).classify()
    }
    #[inline]
    fn is_control(&self) -> bool {
        (**self).is_control()
    }
    #[inline]
    fn len_utf8(&self) -> usize {
        (**self).len_utf8()
    }
    #[inline]
    fn is_empty(&self) -> bool {
        (**self).is_empty()
    }
    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        (**self).try_inline()
    }
    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        (**self).try_extended(ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::*;
    use super::*;
    use crate::{Buffer, Cell};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    #[test]
    fn every_shape_resolves_to_the_same_handle() {
        let mut arena = Arena::new();
        let expected = Grapheme::from_char('中');
        let owned = String::from("中");

        for source in [
            '中'.as_cluster(),
            "中".as_cluster(),
            (&"中").as_cluster(),
            owned.as_cluster(),
            expected.as_cluster(),
            Cluster::new('中').as_cluster(),
        ]
        .map(|c| c.unwrap())
        {
            assert_eq!(source.try_extended(&mut arena).unwrap(), expected);
            assert_eq!(source.classify(), (2, GraphemeCategory::Text));
        }
        assert!(arena.is_empty(), "a single scalar never reaches the arena");
    }

    /// Every impl must route to the classifier rather than restate its rules.
    /// `char` used to carry its own copy that tested whitespace before control,
    /// so `'\n'` measured 1 cell wide and classed `Whitespace` — while the very
    /// same `'\n'` minted through `Grapheme::from_ascii` came out `(0, Control)`.
    #[test]
    fn control_scalars_never_pass_for_whitespace() {
        for c in ['\n', '\t', '\r', '\u{0b}', '\u{85}'] {
            let mut buf = [0u8; 4];
            let s: &str = c.encode_utf8(&mut buf);

            assert_eq!(c.classify(), (0, GraphemeCategory::Control), "{c:?}");
            assert_eq!(s.classify(), (0, GraphemeCategory::Control), "{c:?}");
            assert!(c.is_control() && s.is_control(), "{c:?}");
            assert_eq!(
                Grapheme::from_char(c).classify(),
                (0, GraphemeCategory::Control)
            );
        }
    }

    /// A `u8` source is an ASCII byte, and must agree with the same scalar
    /// everywhere — it used to mint a Latin-1 `char` from the payload while
    /// `as_cluster` rejected the very same byte.
    #[test]
    fn an_ascii_byte_is_the_same_source_as_its_scalar() {
        for b in 0u8..=127 {
            let c = b as char;

            assert_eq!(b.classify(), c.classify(), "{b:?}");
            assert_eq!(b.try_inline().unwrap(), Grapheme::from_char(c), "{b:?}");
            assert_eq!(b.len_utf8(), 1, "{b:?}");
            assert_eq!(b.is_control(), c.is_control(), "{b:?}");
        }
    }

    #[test]
    #[should_panic(expected = "not ASCII")]
    fn a_non_ascii_byte_is_rejected() {
        let _ = 0x80u8.classify();
    }

    /// A handle already carries its width and class, so `classify` must read the
    /// tag bits back rather than re-derive from the payload — an extended handle
    /// has no scalar to re-derive from, and used to come back `Text` with the
    /// interned cluster's `Emoji` class silently dropped.
    #[test]
    fn a_handle_classifies_as_itself() {
        let mut arena = Arena::new();

        for text in ["a", " ", "中", "\u{0301}", "\x01"] {
            let g = arena.insert(text);
            assert!(g.is_inline(), "{text:?}");
            assert_eq!(g.classify(), text.classify(), "{text:?}");
        }

        let family = arena.insert(FAMILY);
        assert!(family.is_extended());
        assert_eq!(family.classify(), (2, GraphemeCategory::Emoji));
        // ...and an extended handle has no text of its own to hand back.
        assert_eq!(family.as_cluster(), None);
        assert_eq!(arena.get(family).unwrap(), FAMILY);
    }

    /// Only the base scalar decides control-ness — a full-cluster scan was both
    /// wrong (a combining mark after `e` is not a control) and O(cluster) on the
    /// hottest filter in the crate.
    #[test]
    fn only_the_base_scalar_decides_controlness() {
        assert!("\x1b".is_control());
        assert!(!"e\u{0301}".is_control());
        assert!(!FAMILY.is_control());
        assert!("".is_control(), "an empty cluster paints nothing");
    }

    #[test]
    fn try_inline_reports_what_needs_an_arena() {
        assert!("a".try_inline().is_ok());
        assert!(FAMILY.try_inline().is_err());
        assert!(matches!(
            "e\u{0301}".try_inline(),
            Err(GraphemeError::AllocationRequested { .. })
        ));
    }

    #[test]
    fn extended_substitutes_rather_than_panicking() {
        // `Null` never interns, so this is the "no arena" answer.
        let g = FAMILY.extended(&mut Inline);
        assert_eq!(g, Grapheme::REPLACEMENT);
        assert_eq!(g.display_width(), 1, "the row's columns stay aligned");
    }

    #[test]
    #[should_panic(expected = "needs an arena")]
    fn inline_panics_on_a_cluster() {
        let _ = FAMILY.inline();
    }

    /// One grapheme: the two front doors.
    #[test]
    fn a_single_source_mints_through_into_source_or_grapheme() {
        let mut arena = Arena::new();

        // Context-free, for anything that is one scalar.
        assert_eq!(Grapheme::inline('中'), Grapheme::from_char('中'));
        assert!(Grapheme::try_inline(FAMILY).is_err());

        // With a context, for anything at all.
        let family = Grapheme::try_extended(FAMILY, &mut arena).unwrap();
        assert!(family.is_extended());
        assert_eq!(arena.get(family).unwrap(), FAMILY);

        // Every input shape reaches the same handle.
        let owned = String::from("中");
        for source in [
            Grapheme::extended('中', &mut arena),
            Grapheme::extended("中", &mut arena),
            Grapheme::extended(&owned, &mut arena),
            Grapheme::extended(family, &mut arena),
        ] {
            assert!(source.is_inline() || source == family);
        }
    }

    /// Many graphemes: the trait, the constructor, and the late-bound context.
    #[test]
    fn many_sources_mint_through_into_sources_or_graphemes() {
        let mut arena = Arena::new();

        // The trait, with no arena.
        assert_eq!("abc".graphemes().count(), 3);

        // The constructor, with one.
        let handles: Vec<_> = Graphemes::extended(FAMILY, &mut arena).collect();
        assert!(handles[0].is_extended());

        // The context attached after the fact — what a consumer that owns an arena
        // does with sources it was handed.
        let late: Vec<_> = FAMILY.graphemes().with_context(&mut arena).collect();
        assert_eq!(late, handles);

        // ...and the fallible tier, for callers that want the error.
        assert!(Graphemes::try_inline(FAMILY).any(|g| g.is_err()));
        assert!(Graphemes::try_extended(FAMILY, &mut arena).all(|g| g.is_ok()));
    }

    /// One generic bound, every family — no turbofish, no named marker.
    #[test]
    fn one_bound_accepts_every_source_family() {
        fn count(sources: impl Sources) -> usize {
            sources.graphemes().count()
        }

        let owned = String::from("ab");
        let vec = vec!['a', 'b', 'c'];
        let mut arena = Arena::new();

        // Text.
        assert_eq!(count("héllo"), 5);
        assert_eq!(count(&owned), 2);
        // A single source.
        assert_eq!(count('中'), 1);
        assert_eq!(count(Grapheme::SPACE), 1);
        // Any iterable of sources, including arbitrary iterators...
        assert_eq!(count(vec.clone()), 3);
        assert_eq!(count(&vec), 3);
        assert_eq!(count(["ab", "cd"]), 2);
        assert_eq!(count(Sourced("xy".chars().rev())), 2);
        assert_eq!(count(Sourced(std::iter::repeat_n('-', 4))), 4);
        // ...and a `Graphemes`, which is just an iterator of handles.
        assert_eq!(count(Graphemes::extended(FAMILY, &mut arena)), 1);
    }

    /// The payoff: a consumer takes sources and needs no arena parameter, because
    /// the context rides in with them.
    #[test]
    fn buffer_writes_take_sources_and_never_an_arena() {
        let mut arena = Arena::new();
        let mut buffer = Buffer::new(20, 4);

        // No arena in sight.
        assert_eq!(buffer.line((0u16, 0u16), "abc", None), Some(3));
        assert_eq!(buffer[(0u16, 0u16)], Cell::new('a'));

        // The same call, now able to render an extended cluster.
        buffer.line((0u16, 1u16), Graphemes::extended(FAMILY, &mut arena), None);
        assert_eq!(arena.get(buffer[(0u16, 1u16)].grapheme()).unwrap(), FAMILY);

        // Without one it degrades to the replacement rather than failing.
        buffer.line((0u16, 2u16), FAMILY, None);
        assert_eq!(buffer[(0u16, 2u16)].grapheme(), Grapheme::REPLACEMENT);

        // Sources that are not text at all.
        assert_eq!(buffer.line((0u16, 3u16), ['x', 'y'], None), Some(2));
        assert_eq!(buffer.text(0.., "hi", None), Some(2));

        // Out of bounds is `None`, not a panic — `set_line` used to slice the row
        // unchecked.
        assert_eq!(buffer.line((0u16, 99u16), "off the end", None), None);
    }
}
