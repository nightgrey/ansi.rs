//! [`Source`] / [`Sources`] — the "anything that can become a grapheme" seam.
//!
//! Two traits, split by how many graphemes come out:
//!
//! - [`Source`] — exactly one. `char`, `&str`, `String`, and [`Grapheme`]
//!   itself (so a handle can be passed anywhere text can, and round-trips).
//! - [`Sources`] — zero or more. Containers and iterables.
//!
//! [`InlineSource`] is the lever on top: a source that *provably* needs no
//! arena, which is what makes infallible, context-free call sites like
//! [`Cell::new`](crate::Cell::new) possible.
//!
//! # No blanket `impl<I: IntoIterator> Sources for I`
//!
//! It doesn't compile: it conflicts with the `char` impl, on the grounds that
//! std could add `IntoIterator for char` in future. Hence the concrete impls
//! per container below.

use super::GraphemeContextMut;
use crate::classifier::GraphemeClassifier;
use crate::{Cluster, Grapheme, GraphemeClass, GraphemeError};
use std::marker::Destruct;

/// Something that can become a single [`Grapheme`].
pub trait Source {
    fn try_new(
        &self,
        ctx: Option<&mut impl GraphemeContextMut>,
    ) -> Result<Grapheme, GraphemeError> {
        match ctx {
            Some(ctx) => ctx.try_insert(self),
            None => self.try_inline(),
        }
    }
    /// Resolve, interning into `ctx` if the source can't be inlined.
    ///
    /// `C: ?Sized` so `&mut dyn GraphemeContextMut` works here.
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError>;

    /// Resolve without any context.
    ///
    /// Returns [`AllocationRequested`](GraphemeError::AllocationRequested) for
    /// sources that must intern.
    fn try_inline(&self) -> Result<Grapheme, GraphemeError>;

    /// Display width and [`GraphemeClass`], in one pass.
    ///
    /// Implementations must agree with
    /// [`classify_char`](super::classify_char) /
    /// [`classify_cluster`](super::classify_cluster) — those are the crate's
    /// only width and class policy, and this method exists to dispatch to them,
    /// never to restate them. Two call sites disagreeing here mint unequal
    /// handles for equal text, which silently breaks handle equality and with it
    /// cell diffing.
    fn classify(&self) -> (u8, GraphemeClass);

    /// Display width in terminal cells, `0..=2`.
    ///
    /// Spelled `display_width` rather than `width` so it can never be ambiguous
    /// with [`UnicodeWidthStr::width`](unicode_width::UnicodeWidthStr::width),
    /// which is in scope wherever text is measured and answers a subtly
    /// different question (this one applies the crate's cluster policy).
    ///
    /// This is [`classify`](Self::classify)'s first field; prefer `classify`
    /// when you want both, so the source is only scanned once.
    fn display_width(&self) -> u8 {
        self.classify().0
    }

    /// Returns the [`GraphemeClass`] of this source.
    fn class(&self) -> GraphemeClass {
        self.classify().1
    }

    /// `true` when this source is a C0/C1 control and so cannot occupy a cell.
    ///
    /// This is the predicate [`Sources::sources`](crate::Sources::sources)
    /// filters on. Prefer testing a minted [`Grapheme::is_control`] where one is
    /// already in hand — that reads a tag bit instead of classifying.
    fn is_control(&self) -> bool {
        self.class() == GraphemeClass::Control
    }

    /// This source's text, borrowed or materialised.
    fn as_cluster(&self) -> Cluster<'_>;
}

/// A [`Source`] that does not need an arena.
pub const trait InlineSource: Source + [const] Destruct {
    fn inline(&self) -> Grapheme;
}

impl Source for Grapheme {
    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        _: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        Ok(*self)
    }
    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Ok(*self)
    }

    /// Zero for an extended handle: its bytes live in an arena, and resolving
    /// them needs a context this method doesn't have.
    #[inline]
    /// Read straight back out of the tag bits — no reclassification.
    ///
    /// Re-deriving from the payload would be both wasted work and *lossy*: an
    /// extended handle has no scalar to inspect, so an interned ZWJ sequence
    /// would come back `Text` instead of [`GraphemeClass::Emoji`]. Freezing the
    /// answer into the handle at mint time is the whole point of the encoding,
    /// and this is what makes a handle round-trip through [`Source`] unchanged.
    fn classify(&self) -> (u8, GraphemeClass) {
        (self.width(), self.class())
    }

    #[inline]
    fn display_width(&self) -> u8 {
        Grapheme::width(*self)
    }

    fn class(&self) -> GraphemeClass {
        Grapheme::class(*self)
    }
    #[inline]
    fn as_cluster(&self) -> Cluster<'_> {
        Grapheme::as_cluster_or(*self, "")
    }
}

/// A handle is already resolved, so this is const and free.
const impl InlineSource for Grapheme {
    #[inline]
    fn inline(&self) -> Grapheme {
        *self
    }
}

impl Source for char {
    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        _: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from_char(*self))
    }
    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from_char(*self))
    }
    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        GraphemeClassifier::from_char(*self)
    }
    #[inline]
    fn as_cluster(&self) -> Cluster<'_> {
        Cluster::from(*self)
    }
}

/// Every scalar is inline by construction — the payload *is* a scalar.
///
/// Not const: classification goes through `unicode_width`, which isn't.
impl InlineSource for char {
    #[inline]
    fn inline(&self) -> Grapheme {
        Grapheme::from_char(*self)
    }
}

impl Source for u8 {
    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        _: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from_ascii(*self))
    }
    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Ok(Grapheme::from_ascii(*self))
    }

    fn classify(&self) -> (u8, GraphemeClass) {
        GraphemeClassifier::from_ascii(*self)
    }

    #[inline]
    fn as_cluster(&self) -> Cluster<'_> {
        Cluster::from(*self)
    }
}

/// ASCII classifies in const, so `const C: Cell = Cell::new(b'x')` works.
///
/// # Panics
///
/// If the byte is not ASCII — at compile time in a const context.
const impl InlineSource for u8 {
    #[inline]
    fn inline(&self) -> Grapheme {
        Grapheme::from_ascii(*self)
    }
}

impl Source for str {
    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        // The inline-or-intern policy lives on the context, once.
        ctx.try_insert(self)
    }

    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        Grapheme::try_from_str(self)
    }

    /// Only the base scalar is inspected: a control is always its own cluster,
    /// so no later scalar can make one control.
    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        GraphemeClassifier::from_cluster(self)
    }
    #[inline]
    fn as_cluster(&self) -> Cluster<'_> {
        Cluster::from(self)
    }
}

/// A `&str` is an inline source only when it holds a single scalar.
///
/// Kept infallible for the ergonomics of literals — `Cell::new("a")`,
/// `Grapheme::inline("世")` — where the condition is obvious at the call site.
/// Multi-scalar clusters need [`Arena::insert`](crate::Arena::insert).
///
/// # Panics
///
/// If the string holds more than one scalar.
impl InlineSource for &str {
    #[inline]
    fn inline(&self) -> Grapheme {
        Grapheme::from_str(self)
    }
}

impl Source for String {
    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        <str as Source>::try_extended(self, ctx)
    }
    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        <str as Source>::try_inline(self)
    }
    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        <str as Source>::classify(self)
    }
    #[inline]
    fn display_width(&self) -> u8 {
        <str as Source>::display_width(self)
    }
    #[inline]
    fn class(&self) -> GraphemeClass {
        <str as Source>::class(self)
    }
    #[inline]
    fn as_cluster(&self) -> Cluster<'_> {
        <str as Source>::as_cluster(self)
    }
}

impl<S: Source + ?Sized> Source for &S {
    #[inline]
    fn try_extended<C: GraphemeContextMut + ?Sized>(
        &self,
        ctx: &mut C,
    ) -> Result<Grapheme, GraphemeError> {
        (**self).try_extended(ctx)
    }
    #[inline]
    fn try_inline(&self) -> Result<Grapheme, GraphemeError> {
        (**self).try_inline()
    }
    #[inline]
    fn classify(&self) -> (u8, GraphemeClass) {
        (**self).classify()
    }
    #[inline]
    fn display_width(&self) -> u8 {
        (**self).display_width()
    }
    #[inline]
    fn class(&self) -> GraphemeClass {
        (**self).class()
    }
    #[inline]
    fn as_cluster(&self) -> Cluster<'_> {
        (**self).as_cluster()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContext, Sources};

    #[test]
    fn every_shape_resolves_to_the_same_handle() {
        let mut arena = Arena::new();
        let expected = Grapheme::from_char('中');
        let owned = String::from("中");

        assert_eq!(Grapheme::extended('中', &mut arena), expected);
        assert_eq!(Grapheme::extended("中", &mut arena), expected);
        assert_eq!(Grapheme::extended(&"中", &mut arena), expected);
        assert_eq!(Grapheme::extended(&owned, &mut arena), expected);
        assert_eq!(Grapheme::extended(expected, &mut arena), expected);
        assert!(arena.is_empty());
    }

    #[test]
    fn cell_width_agrees_across_shapes() {
        let owned = String::from("中");
        assert_eq!('中'.display_width(), 2);
        assert_eq!("中".display_width(), 2);
        assert_eq!(owned.display_width(), 2);
        assert_eq!(Grapheme::from_char('中').width(), 2);
        assert_eq!(b'a'.display_width(), 1);
        assert_eq!("👨\u{200D}👩".display_width(), 2);
        assert_eq!("\u{0301}".display_width(), 0);
    }

    /// Every impl must route to `classify_char`/`classify_cluster` rather than
    /// restate the rules. `char` used to carry its own copy that tested
    /// whitespace before control, so `'\n'` measured 1 cell wide and classed
    /// `Whitespace` — while the very same `'\n'` minted through
    /// `Grapheme::from_ascii` came out `(0, Control)`.
    #[test]
    fn control_scalars_never_pass_for_whitespace() {
        for c in ['\n', '\t', '\r', '\u{0b}', '\u{85}'] {
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);

            assert_eq!(c.classify(), (0, GraphemeClass::Control), "{c:?}");
            assert_eq!(s.classify(), (0, GraphemeClass::Control), "{c:?}");
            assert_eq!(c.display_width(), 0, "{c:?}");
            assert!(
                c.is_control() && s.class() == GraphemeClass::Control,
                "{c:?}"
            );

            // And the handle the source mints agrees with all of it.
            let g = Grapheme::from_char(c);
            assert_eq!(g.classify(), (0, GraphemeClass::Control), "{c:?}");
        }
    }

    /// A handle already carries its width and class, so `classify` must read the
    /// tag bits back rather than re-derive from the payload — an extended handle
    /// has no scalar to re-derive from, and used to come back `Text` with the
    /// interned cluster's `Emoji` class silently dropped.
    #[test]
    fn a_handle_classifies_as_itself() {
        let mut arena = Arena::new();

        for source in ["a", " ", "中", "\u{0301}", "\x01"] {
            let g = arena.insert(source);
            assert!(g.is_inline(), "{source:?}");
            assert_eq!(g.classify(), source.classify(), "{source:?}");
        }

        let family = arena.insert("👨\u{200D}👩\u{200D}👧");
        assert!(family.is_extended());
        assert_eq!(family.classify(), (2, GraphemeClass::Emoji));
        assert_eq!(family.display_width(), 2);
    }

    /// `is_control` reads only the base scalar. A control is always its own
    /// cluster, so a *later* scalar cannot make one — and the old full-string
    /// scan was O(cluster) on the hot `Sources::sources` filter.
    #[test]
    fn only_the_base_scalar_decides_controlness() {
        assert_eq!("\x1b".class(), GraphemeClass::Control);
        assert_ne!("e\u{0301}".class(), GraphemeClass::Control);
        assert_ne!("👨\u{200D}👩".class(), GraphemeClass::Control);
        assert_eq!("".class(), GraphemeClass::Control);
    }

    #[test]
    fn try_inline_reports_what_needs_an_arena() {
        assert!("a".try_inline().is_ok());
        assert!(matches!(
            "e\u{0301}".try_inline(),
            Err(GraphemeError::AllocationRequested { .. })
        ));
    }

    #[test]
    fn multi_scalar_sources_intern() {
        let mut arena = Arena::new();
        let g = arena.try_insert("e\u{0301}").unwrap();
        assert!(g.is_extended());
        assert_eq!(arena.len(), 1);
    }

    #[test]
    fn sources_splits_extended_clusters() {
        let text = "a👨\u{200D}👩中";
        let clusters: Vec<_> = text.sources().collect();
        assert_eq!(clusters, ["a", "👨\u{200D}👩", "中"]);
    }

    #[test]
    fn sources_filters_controls() {
        assert_eq!(b"a\x1bb".sources().collect::<Vec<_>>(), b"ab");
        assert_eq!("a\x1bb".sources().collect::<String>(), "ab");
    }
}
