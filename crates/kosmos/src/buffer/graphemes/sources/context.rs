//! The two sides of grapheme storage, as `dyn`-compatible traits.
//!
//! Splitting read from write means a paint pass can take `&dyn
//! GraphemeContext` and provably not grow the arena, while the recording pass
//! takes `&mut dyn GraphemeContextMut`.
//!
//! # Where the logic lives
//!
//! Each trait declares the smallest set of *primitives* an implementor must
//! supply — [`get`](GraphemeContext::get) / [`len`](GraphemeContext::len) and
//! [`intern`](GraphemeContextMut::intern) — and defines everything else on top
//! of them. The inline-or-intern policy is deliberately **not** here: it lives
//! on [`Source::try_extended`](crate::Source::try_extended), written once, and
//! `intern` is the unconditional primitive underneath it. That split is also
//! what keeps these traits object-safe — a `fn intern(&mut self, impl
//! IntoSource)` is a generic method, and a trait carrying one is not
//! `dyn`-compatible no matter what its docs claim.
//!
//! [`GraphemeContextExt`] adds the generic conveniences back on top, for
//! callers that have a concrete context.

use crate::{
    Arena, Cluster, Grapheme, GraphemeError, IntoSource, IntoSources, Source, TryGraphemes,
};

/// Read side: resolve handles to text.
///
/// `dyn`-compatible — no generic methods, no `Self: Sized`.
pub trait GraphemeContext {
    /// Resolve a handle to its text.
    ///
    /// Works for **both** kinds of handle: an extended one borrows from the
    /// context, an inline one materialises its scalar into the returned
    /// [`Cluster`]. Only a dangling extended slot yields `None`.
    fn get(&self, grapheme: Grapheme) -> Option<Cluster<'_>>;

    /// Number of interned clusters. Inline graphemes aren't counted — they
    /// aren't stored.
    fn len(&self) -> usize;

    /// [`get`](Self::get) with a fallback for unresolvable handles.
    ///
    /// The fallback is a `&str` rather than an `impl Into<Cluster>` on purpose:
    /// a generic method would make this trait — advertised right above as
    /// `dyn`-compatible — not `dyn`-compatible at all. It silently wasn't, until
    /// `works_through_dyn` actually spelled out `&dyn GraphemeContext`.
    fn get_or<'a>(&'a self, grapheme: Grapheme, default: &'a str) -> Cluster<'a> {
        self.get(grapheme).unwrap_or(Cluster::from_str(default))
    }

    /// `true` when this context can resolve `grapheme`.
    fn contains(&self, grapheme: Grapheme) -> bool {
        self.get(grapheme).is_some()
    }

    /// `true` when nothing is interned. Says nothing about inline handles.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Write side: store cluster text and hand back a handle for it.
pub trait GraphemeContextMut: GraphemeContext {
    /// Store `cluster` and return the handle that resolves to it.
    ///
    /// This is the **unconditional** primitive: it is what a source falls back
    /// to when it cannot be inlined. Prefer
    /// [`try_insert`](GraphemeContextExt::try_insert) or
    /// [`Source::try_extended`](crate::Source::try_extended), which inline a
    /// single scalar instead of spending a slot on it. Implementors must return
    /// an *inline* handle for single-scalar text anyway — equal text has to mint
    /// equal handles, or cell diffing quietly compares unequal `u32`s for the
    /// same glyph.
    fn intern(&mut self, cluster: &str) -> Result<Grapheme, GraphemeError>;
}

/// The generic conveniences, on top of any context.
///
/// Separate from [`GraphemeContextMut`] because these take `impl IntoSource`:
/// a generic method would cost `dyn` compatibility, and a `&mut dyn
/// GraphemeContextMut` is exactly what a paint pass wants to hold.
pub trait GraphemeContextExt: GraphemeContextMut {
    /// Turn a source into a handle, using the context only if it must.
    ///
    /// Single-scalar sources come back **inline** — untouched arena, no
    /// allocation. Everything else is interned, deduplicated against what's
    /// already stored.
    #[inline]
    fn try_insert(&mut self, source: impl IntoSource) -> Result<Grapheme, GraphemeError> {
        source.into_source().try_extended(self)
    }

    /// [`try_insert`](Self::try_insert) with [`Grapheme::REPLACEMENT`]
    /// substituted for a cluster this context won't take.
    #[inline]
    fn insert(&mut self, source: impl IntoSource) -> Grapheme {
        source.into_source().extended(self)
    }

    /// A handle per source, interning whatever needs it — the many-graphemes
    /// counterpart of [`try_insert`](Self::try_insert).
    ///
    /// Equivalent to `sources.into_graphemes().with_context(self)`, which is
    /// the spelling to prefer when the context is not already the receiver.
    #[inline]
    fn try_insert_all<S: IntoSources<K>, K>(
        &mut self,
        sources: S,
    ) -> TryGraphemes<S::Iter, &mut Self> {
        sources.encode().with_context(self).fallible()
    }
}

impl<C: GraphemeContextMut + ?Sized> GraphemeContextExt for C {}

/// A borrowed context is a context — which is what lets [`Graphemes`] hold its
/// context *by value* and still be handed `&mut arena`.
///
/// [`Graphemes`]: crate::Graphemes
impl<C: GraphemeContext + ?Sized> GraphemeContext for &C {
    #[inline]
    fn get(&self, grapheme: Grapheme) -> Option<Cluster<'_>> {
        (**self).get(grapheme)
    }

    #[inline]
    fn len(&self) -> usize {
        (**self).len()
    }
}

impl<C: GraphemeContext + ?Sized> GraphemeContext for &mut C {
    #[inline]
    fn get(&self, grapheme: Grapheme) -> Option<Cluster<'_>> {
        (**self).get(grapheme)
    }

    #[inline]
    fn len(&self) -> usize {
        (**self).len()
    }
}

impl<C: GraphemeContextMut + ?Sized> GraphemeContextMut for &mut C {
    #[inline]
    fn intern(&mut self, cluster: &str) -> Result<Grapheme, GraphemeError> {
        (**self).intern(cluster)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::*;

    const FAMILY: &str = "👨\u{200D}👩";

    #[test]
    fn works_through_dyn() {
        let mut arena = Arena::new();
        let ctx: &mut dyn GraphemeContextMut = &mut arena;

        let inline = ctx.try_insert("A").unwrap();
        let extended = ctx.try_insert(FAMILY).unwrap();

        assert!(inline.is_inline());
        assert!(extended.is_extended());

        let ctx: &dyn GraphemeContext = &arena;
        assert_eq!(ctx.get(inline).unwrap(), "A");
        assert_eq!(ctx.get(extended).unwrap(), FAMILY);
        assert_eq!(ctx.len(), 1, "only the extended cluster is stored");
    }

    /// The primitive is unconditional in the sense that it always stores what
    /// genuinely needs storing — but a scalar is not that, whichever door it
    /// came in through.
    #[test]
    fn interning_a_scalar_still_yields_the_inline_handle() {
        let mut arena = Arena::new();
        let interned = arena.intern("中").unwrap();

        assert_eq!(interned, Grapheme::from_char('中'));
        assert!(interned.is_inline());
        assert!(arena.is_empty());
    }

    #[test]
    fn a_borrowed_context_is_a_context() {
        let mut arena = Arena::new();
        let ctx = &mut arena;
        let g = ctx.try_insert(FAMILY).unwrap();

        assert!(g.is_extended());
        assert_eq!(ctx.get(g).unwrap(), FAMILY);
        assert_eq!(arena.len(), 1);
    }

    #[test]
    fn the_inline_context_refuses_only_what_needs_allocating() {
        let mut ctx = Null;
        assert_eq!(ctx.try_insert('中').unwrap(), Grapheme::from_char('中'));
        assert!(matches!(
            ctx.try_insert(FAMILY),
            Err(GraphemeError::AllocationRequested { .. })
        ));
        assert_eq!(ctx.insert(FAMILY), Grapheme::REPLACEMENT);
    }

    #[test]
    fn a_dangling_slot_does_not_resolve() {
        let arena = Arena::new();
        let bogus = Grapheme::from_extended_raw_parts(7, 1, crate::GraphemeClass::Text);
        assert_eq!(arena.get(bogus), None);
        assert!(!arena.contains(bogus));
        assert_eq!(arena.get_or(bogus, "?"), "?");
    }
}
