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
//! [`try_intern`](GraphemeContextMut::try_intern) — and defines everything else on top
//! of them. The inline-or-intern policy is deliberately **not** here: it lives
//! on [`Source::try_extended`](crate::Source::try_extended), written once, and
//! `try_intern` is the unconditional primitive underneath it. That split is also
//! what keeps these traits object-safe — a `fn try_intern(&mut self, impl
//! Source)` is a generic method, and a trait carrying one is not
//! `dyn`-compatible no matter what its docs claim.
//!
//! [`GraphemeContextExt`] adds the generic conveniences back on top, for
//! callers that have a concrete context.

use crate::{Cluster, Grapheme, GraphemeError, Source, Sources, TryGraphemes};

/// Read side: resolve handles to text.
pub trait GraphemeContext {
    /// Resolve a handle to its text.
    ///
    /// Works for **both** kinds of handle: an extended one borrows from the
    /// context, an inline one materialises its scalar into the returned
    /// [`Cluster`]. Only a dangling extended slot yields `None`.
    ///
    /// The handle is taken **by value** — it is a `Copy` `u32`, so a `&Grapheme`
    /// parameter buys nothing and costs a lifetime: `&'x Grapheme` would appear
    /// in the signature and force the resolved text to live as long as the
    /// *handle* borrow, which for a temporary handle is not where the text
    /// lives. The returned text borrows the *context*, never the handle.
    fn get(&self, grapheme: Grapheme) -> Option<Cluster<'_>>;

    /// [`get`](Self::get) with a fallback for unresolvable handles.
    ///
    /// Both the context and the fallback outlive the result, so they share one
    /// lifetime: the default `&'a str` is returned as-is when `get` yields
    /// nothing.
    fn get_or<'a>(&'a self, grapheme: Grapheme, default: &'a str) -> Cluster<'a> {
        self.get(grapheme).unwrap_or_else(|| Cluster::new(default))
    }

    /// `true` when the handle resolves in this context.
    fn contains(&self, grapheme: Grapheme) -> bool {
        self.get(grapheme).is_some()
    }

    /// Number of interned clusters. Inline graphemes aren't counted — they
    /// aren't stored.
    fn len(&self) -> usize;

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
    fn try_intern(&mut self, cluster: &str) -> Result<Grapheme, GraphemeError>;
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
    fn try_insert(&mut self, source: impl Source) -> Result<Grapheme, GraphemeError> {
        source.try_extended(self)
    }

    /// [`try_insert`](Self::try_insert) with [`Grapheme::REPLACEMENT`]
    /// substituted for a cluster this context won't take.
    #[inline]
    fn insert(&mut self, source: impl Source) -> Grapheme {
        source.extended(self)
    }

    /// A handle per source, interning whatever needs it — the many-graphemes
    /// counterpart of [`try_insert`](Self::try_insert).
    ///
    /// Equivalent to `sources.into_graphemes().with_context(self)`, which is
    /// the spelling to prefer when the context is not already the receiver.
    #[inline]
    fn try_insert_all<S: Sources>(&mut self, sources: S) -> TryGraphemes<S::Iter, &mut Self> {
        sources.graphemes().with_context(self).fallible()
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
    fn try_intern(&mut self, cluster: &str) -> Result<Grapheme, GraphemeError> {
        (**self).try_intern(cluster)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::*;
    use super::*;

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
        let interned = arena.try_intern("中").unwrap();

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
        let mut ctx = Inline;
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
        let bogus = Grapheme::from_extended_raw_parts(7, 1, crate::GraphemeCategory::Text);
        assert_eq!(arena.get(bogus), None);
        assert!(!arena.contains(bogus));
        assert_eq!(arena.get_or(bogus, "?"), "?");
    }
}
