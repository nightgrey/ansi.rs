//! [`Source`] — the "this is exactly one grapheme" input seam.
//!
//! One enum, one conversion trait. Every source-side *policy* — classification,
//! control-ness, the inline-or-intern decision — lives on the enum, written
//! once. [`AsSource`] only converts, so a new input type cannot get the
//! policy subtly wrong; it can only convert wrong, which is loud.
//!
//! The predecessor was a `Source` *trait* that restated the policy once per
//! input type. It drifted twice (`char` and `&str` disagreeing about whether
//! `'\n'` was whitespace or a control), and since handle equality *is* text
//! equality, drift there silently broke cell diffing.

use similar::DiffableStr;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use super::super::GraphemeClassifier;
use crate::{Cluster, Grapheme, GraphemeClass, GraphemeContextExt, GraphemeContextMut, GraphemeError};

pub trait AsSource {
    fn as_cluster(&self) -> Option<Cluster<'_>>;

    fn classify(&self) -> (u8, GraphemeClass);

    #[inline]
    fn class(&self) -> GraphemeClass {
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
    #[inline]
    fn column_width(&self) -> u8 {
        self.display_width().max(1)
    }

    fn is_control(&self) -> bool;

    fn len_utf8(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len_utf8() == 0
    }


    fn try_inline(&self) -> Result<Grapheme, GraphemeError>;

    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError>;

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
    /// [`Null`](crate::Null) context) rather than a call-site mistake — and
    /// `REPLACEMENT` is one cell wide, so the row's columns stay aligned where
    /// dropping the cluster would shift every later one left.
    #[inline]
    fn extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Grapheme {
        self.try_extended(ctx).unwrap_or(Grapheme::REPLACEMENT)
    }
}
impl AsSource for char {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::from_char(*self))
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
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
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        self.try_inline()
    }
}
impl AsSource for u8 {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::from_byte(*self))
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        GraphemeClassifier::ascii(*self)
    }

    #[inline]
    fn is_control(&self) -> bool {
        char::is_control(*self as char)
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        char::len_utf8(*self as char)
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from_char(*self as char))
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        self.try_inline()
    }
}
impl AsSource for str {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(Cluster::from_str(self))
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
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
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        self.try_inline().or_else(|error| match error {
            GraphemeError::AllocationRequested { .. } => ctx.intern(self),
            _ => Err(error),
        })
    }
}
impl AsSource for String {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        str::as_cluster(self)
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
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
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        str::try_extended(self, ctx)
    }
}
impl AsSource for Grapheme {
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
    fn classify(&self) -> (u8, GraphemeClass) {
        (Grapheme::display_width(*self), Grapheme::class(*self))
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
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        Ok(*self)
    }
}
impl AsSource for Cluster<'_> {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Some(*self)
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        <str as AsSource>::classify(self.as_str())
    }

    #[inline]
    fn is_control(&self) -> bool {
        <str as AsSource>::is_control(self.as_str())
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        <str as AsSource>::len_utf8(self.as_str())
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Grapheme::try_from_str(self.as_str())
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        self.try_inline().or_else(|error| match error {
            GraphemeError::AllocationRequested { .. } => ctx.intern(self.as_str()),
            _ => Err(error),
        })
    }
}
impl<S: AsSource + ?Sized> AsSource for &S {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        (**self).as_cluster()
    }
    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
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
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        (**self).try_extended(ctx)
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use super::super::super::*;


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
            Cluster::from_char('中').as_cluster(),
        ].map(|c| c.unwrap()) {
            assert_eq!(source.try_extended(&mut arena).unwrap(), expected);
            assert_eq!(source.classify(), (2, GraphemeClass::Text));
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

            assert_eq!(
                c.classify(),
                (0, GraphemeClass::Control),
                "{c:?}"
            );
            assert_eq!(
                s.classify(),
                (0, GraphemeClass::Control),
                "{c:?}"
            );
            assert!(
                c.is_control() && s.is_control(),
                "{c:?}"
            );
            assert_eq!(
                Grapheme::from_char(c).classify(),
                (0, GraphemeClass::Control)
            );
        }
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
            assert_eq!(
                g.classify(),
                text.classify(),
                "{text:?}"
            );
        }

        let family = arena.insert(FAMILY);
        assert!(family.is_extended());
        assert_eq!(family.classify(), (2, GraphemeClass::Emoji));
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
        assert!(
            "".is_control(),
            "an empty cluster paints nothing"
        );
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
        let g = FAMILY.extended(&mut Null);
        assert_eq!(g, Grapheme::REPLACEMENT);
        assert_eq!(g.display_width(), 1, "the row's columns stay aligned");
    }

    #[test]
    #[should_panic(expected = "needs an arena")]
    fn inline_panics_on_a_cluster() {
        let _ = FAMILY.inline();
    }
}
