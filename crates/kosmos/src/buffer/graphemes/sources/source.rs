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

pub trait AsSource: IntoSource {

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
        GraphemeClassifier::char(*self as char)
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


    #[inline]
    fn is_control(&self) -> bool {
        self.chars().any(char::is_control)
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

    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        (self.display_width(), self.class())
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


impl AsSource for Source<'_> {
    #[inline]
    fn as_cluster(&self) -> Option<Cluster<'_>> {
        Self::as_cluster(self)
    }

    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        Self::classify(self)
    }

    #[inline]
    fn is_control(&self) -> bool {
        Self::is_control(self)
    }

    #[inline]
    fn len_utf8(&self) -> usize {
        Self::len_utf8(self)
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Self::try_inline(self)
    }

    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Result<Grapheme, GraphemeError> {
        Self::try_extended(self, ctx)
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

impl IntoSource for char {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        Source::Char(*self)
    }
}

/// Anything that *is* exactly one grapheme: text, or an existing handle.
///
/// The whole contract is conversion — one method, no policy.
///
/// The `&self` receiver (not `self`) is what lets owned containers
/// (`Vec<String>`, `SmallVec<[char; N]>`) participate: conversion borrows,
/// minting consumes the borrow inside the call, nothing escapes. It is also why
/// the pipeline adaptors call `into_source()` *inside* their loop bodies — a
/// `Source<'_>` held across iterator items would dangle.
pub trait IntoSource {
    fn into_source(&self) -> Source<'_>;
}

/// A byte is a source only as ASCII — [`Grapheme::from_ascii`] panics otherwise,
/// and a lone byte `>= 0x80` is not valid UTF-8 to begin with.
impl IntoSource for u8 {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        Source::Char(*self as char)
    }
}


impl IntoSource for str {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        Source::Str(self)
    }
}

impl IntoSource for String {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        Source::Str(self.as_str())
    }
}

impl IntoSource for Grapheme {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        Source::Grapheme(*self)
    }
}

impl IntoSource for Cluster<'_> {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        Source::Str(self.as_str())
    }
}

impl IntoSource for Source<'_> {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        *self
    }
}

/// Blanket for borrowed items. Orphan-rule-safe next to the `str` impl: no
/// crate can ever make `str: IntoSource` twice, so the two cannot overlap.
impl<S: IntoSource + ?Sized> IntoSource for &S {
    #[inline]
    fn into_source(&self) -> Source<'_> {
        (**self).into_source()
    }
}

/// One grapheme on its way to a [`Grapheme`]: text to mint, or a handle that
/// already is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source<'a> {
    /// A single Unicode scalar. Always mintable without an arena.
    Char(char),
    /// Exactly one grapheme cluster of text. Needs an arena iff it holds more
    /// than one scalar.
    Str(&'a str),
    /// An already-minted handle. Passes through minting unchanged and
    /// classifies from its tag bits — which is what makes a handle round-trip
    /// through the pipeline losslessly.
    Grapheme(Grapheme),
}

impl<'a> Source<'a> {
    /// The source's text, when it can be produced without an arena.
    ///
    /// `None` only for an *extended* handle: its bytes live in the arena that
    /// minted it, so resolving one needs
    /// [`GraphemeContext::get`](crate::GraphemeContext::get).
    #[inline]
    pub fn as_cluster(&self) -> Option<Cluster<'a>> {
        match *self {
            Self::Str(s) => Some(Cluster::from_str(s)),
            Self::Char(c) => Some(Cluster::from_char(c)),
            Self::Grapheme(g) => g.as_cluster(),
        }
    }

    /// Width and class in one scan — the crate's only classification policy.
    ///
    /// Text goes to the classifier; a handle reads its tag bits back, which is
    /// free *and* lossless: an interned cluster's class was frozen at mint time,
    /// and an extended handle has no scalar to re-derive from.
    #[inline]
    pub fn classify(&self) -> (u8, GraphemeClass) {
        match *self {
            Self::Str(s) => GraphemeClassifier::str(s),
            Self::Char(c) => GraphemeClassifier::char(c),
            Self::Grapheme(g) => (g.display_width(), g.class()),
        }
    }

    /// Display width in terminal cells, `0..=2`.
    ///
    /// Spelled `display_width` rather than `width` so it can never be ambiguous
    /// with [`UnicodeWidthStr::width`](unicode_width::UnicodeWidthStr::width),
    /// which is in scope wherever text is measured and answers a subtly
    /// different question.
    #[inline]
    pub fn display_width(&self) -> u8 {
        self.classify().0
    }

    #[inline]
    pub fn column_width(&self) -> u8 {
        if self.display_width() == 0 {
            1
        } else {
            self.display_width()
        }
    }

    /// What this source is — text, whitespace, a control, …
    #[inline]
    pub fn class(&self) -> GraphemeClass {
        self.classify().1
    }

    /// `true` for a C0/C1 control, which must never occupy a cell.
    ///
    /// Text tests only its **base scalar**: a control is always its own cluster,
    /// so no later scalar can make one — which keeps this O(1) on the filter
    /// every row write runs. An empty cluster answers `true` as well; it has
    /// nothing to paint either.
    #[inline]
    pub fn is_control(&self) -> bool {
        match *self {
            Self::Grapheme(g) => g.is_control(),
            Self::Char(c) => c.is_control(),
            // Matches `GraphemeClassifier::cluster("")`, which is `Control` for
            // the same reason.
            Self::Str(s) => match s.chars().next() {
                Some(c) => c.is_ascii_control(),
                None => false,
            },
        }
    }

    /// Length of the source's text in UTF-8 bytes.
    ///
    /// An extended handle reports `0`: its bytes are the arena's, and this is
    /// only ever used to size an error message.
    #[inline]
    pub fn len_utf8(&self) -> usize {
        match *self {
            Self::Str(s) => s.len(),
            Self::Char(c) => c.len_utf8(),
            Self::Grapheme(g) => g.len_utf8().unwrap_or(0),
        }
    }

    /// `true` when there is nothing to mint.
    #[inline]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Str(s) => s.is_empty(),
            Self::Char(c) => c.len_utf8() == 0,
            Self::Grapheme(g) => g.is_empty(),
        }
    }

    /// Mint without a context: handles and single-scalar text inline for free;
    /// anything else reports
    /// [`AllocationRequested`](GraphemeError::AllocationRequested).
    #[inline]
    pub fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        match *self {
            Self::Grapheme(g) => Ok(g),
            Self::Char(c) => Ok(Grapheme::from_char(c)),
            Self::Str(s) => Grapheme::try_from_str(s),
        }
    }

    /// Infallible [`try_inline`](Self::try_inline).
    ///
    /// # Panics
    ///
    /// If the source needs an arena. That condition is obvious at the call
    /// sites this exists for — `Cell::new("a")`, `Grapheme::inline('x')` — where
    /// the source is a literal.
    #[inline]
    pub fn inline(&self) -> Grapheme {
        self.try_inline()
            .unwrap_or_else(|e| panic!("Source::inline: {self:?} needs an arena: {e}"))
    }

    /// Mint with a context: inline when possible, intern otherwise.
    ///
    /// **The inline-or-intern policy, written once.** Kept small enough to
    /// inline into the caller: nearly every source is a single scalar and never
    /// reaches [`intern`](GraphemeContextMut::intern), whose body is `#[cold]`
    /// for exactly that reason.
    #[inline]
    pub fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        match self.try_inline() {
            // The only recoverable failure: the cluster needs a home.
            Err(GraphemeError::AllocationRequested { .. }) => match *self {
                Self::Str(s) => ctx.intern(s),
                // `try_inline` cannot ask for an allocation for these.
                Self::Char(_) | Self::Grapheme(_) => unreachable!(),
            },
            result => result,
        }
    }

    /// [`try_extended`](Self::try_extended) with
    /// [`Grapheme::REPLACEMENT`] substituted for a cluster no arena will take.
    ///
    /// Substituting keeps the row's columns aligned, which neither dropping the
    /// cluster (shifts the rest left) nor truncating the row (loses the tail)
    /// does. This is text from the outside world; a full arena or a ZWJ bomb is
    /// not a reason to panic.
    #[inline]
    pub fn extended<C: GraphemeContextMut + ?Sized>(&self, ctx: &mut C) -> Grapheme {
        self.try_extended(ctx).unwrap_or(Grapheme::REPLACEMENT)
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
            '中'.into_source(),
            "中".into_source(),
            (&"中").into_source(),
            owned.into_source(),
            expected.into_source(),
            Cluster::from_char('中').into_source(),
        ] {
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
                c.into_source().classify(),
                (0, GraphemeClass::Control),
                "{c:?}"
            );
            assert_eq!(
                s.into_source().classify(),
                (0, GraphemeClass::Control),
                "{c:?}"
            );
            assert!(
                c.into_source().is_control() && s.into_source().is_control(),
                "{c:?}"
            );
            assert_eq!(
                Grapheme::from_char(c).into_source().classify(),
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
                g.into_source().classify(),
                text.into_source().classify(),
                "{text:?}"
            );
        }

        let family = arena.insert(FAMILY);
        assert!(family.is_extended());
        assert_eq!(family.into_source().classify(), (2, GraphemeClass::Emoji));
        // ...and an extended handle has no text of its own to hand back.
        assert_eq!(family.into_source().as_cluster(), None);
        assert_eq!(arena.get(family).unwrap(), FAMILY);
    }

    /// Only the base scalar decides control-ness — a full-cluster scan was both
    /// wrong (a combining mark after `e` is not a control) and O(cluster) on the
    /// hottest filter in the crate.
    #[test]
    fn only_the_base_scalar_decides_controlness() {
        assert!("\x1b".into_source().is_control());
        assert!(!"e\u{0301}".into_source().is_control());
        assert!(!FAMILY.into_source().is_control());
        assert!(
            "".into_source().is_control(),
            "an empty cluster paints nothing"
        );
    }

    #[test]
    fn try_inline_reports_what_needs_an_arena() {
        assert!("a".into_source().try_inline().is_ok());
        assert!(FAMILY.into_source().try_inline().is_err());
        assert!(matches!(
            "e\u{0301}".into_source().try_inline(),
            Err(GraphemeError::AllocationRequested { .. })
        ));
    }

    #[test]
    fn extended_substitutes_rather_than_panicking() {
        // `Null` never interns, so this is the "no arena" answer.
        let g = FAMILY.into_source().extended(&mut Null);
        assert_eq!(g, Grapheme::REPLACEMENT);
        assert_eq!(g.display_width(), 1, "the row's columns stay aligned");
    }

    #[test]
    #[should_panic(expected = "needs an arena")]
    fn inline_panics_on_a_cluster() {
        let _ = FAMILY.into_source().inline();
    }
}
