use crate::{Glyph, Grapheme, GraphemeSource, GraphemeError};

/// Read side: resolve handles to their text.
///
/// Works for **both** kinds of handle — a scalar one materialises its scalar, an
/// interned one borrows from the context. Only a dangling interned slot yields
/// `None`.
///
/// # Examples
///
/// ```
/// # use kosmos::{Arena, Grapheme, GraphemeContext};
/// let mut arena = Arena::new();
/// let glyph = arena.insert("e\u{0301}");
///
/// assert_eq!(arena.get(glyph).unwrap(), "e\u{0301}");
/// // A handle whose slot this arena never issued does not resolve.
/// let dangling = Grapheme::from_u32(1 << 31 | 7);
/// assert_eq!(arena.get(dangling), None);
/// ```
pub trait GraphemeContext {
    /// Resolve a handle to its text, or `None` if it does not resolve here.
    ///
    /// The handle is taken **by value** — it is a `Copy` `u32`, so a `&Glyph`
    /// parameter buys nothing and costs a lifetime: `&'x Glyph` would force the
    /// returned text to live as long as the *handle* borrow, which for a
    /// temporary handle is not where the text lives. The returned text borrows
    /// the *context*, never the handle.
    fn get(&self, glyph: Grapheme) -> Option<Glyph<'_>>;

    /// [`text`](Self::get) with a fallback for handles that do not resolve.
    ///
    /// Both the context and the fallback outlive the result, so they share one
    /// lifetime.
    fn get_or<'a>(&'a self, glyph: Grapheme, default: &'a str) -> Glyph<'a> {
        self.get(glyph).unwrap_or_else(|| Glyph::from_str(default))
    }

    /// `true` when the handle resolves in this context.
    fn contains(&self, glyph: Grapheme) -> bool {
        self.get(glyph).is_some()
    }

    /// Number of interned clusters. Scalar glyphs are not counted — they are not
    /// stored.
    fn len(&self) -> usize;

    /// `true` when nothing is interned. Says nothing about scalar glyphs.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Write side: store cluster text and hand back the handle that resolves to it.
///
/// This is the *only* trait a painting context has to implement to accept text,
/// and it is deliberately independent of [`GraphemeContext`]: minting a glyph never reads
/// one back, so a write-only context (a scratch buffer, a display list, a
/// serializer) does not have to pretend to resolve.
///
/// # Invariant
///
/// Implementations must return a **scalar** handle for single-scalar text.
/// Equal text has to mint equal handles, or cell diffing quietly compares
/// unequal `u32`s for the same glyph.
///
/// # `dyn` compatibility
///
/// [`mint`](Self::try_intern) is generic over its argument, which would normally cost
/// object safety. It carries `where Self: Sized` instead, so a `&mut dyn
/// Intern` object can still be passed as an `Intern` — which is what a paint
/// pass wants to hold.
///
/// # Examples
///
/// ```
/// # use kosmos::{Arena, Grapheme, GraphemeContextMut};
/// let mut arena = Arena::new();
/// let family = arena.intern("👨\u{200D}👩").unwrap();
/// assert!(family.is_stored());
///
/// // Through a trait object, for a context-agnostic sink.
/// let ctx: &mut dyn GraphemeContextMut = &mut arena;
/// assert_eq!(ctx.intern("中").unwrap(), Grapheme::from('中'));
/// ```
pub trait GraphemeContextMut {
    /// Store `text` and return the handle that resolves to it.
    ///
    /// This is the **unconditional** primitive: it is what a source falls back
    /// to when it cannot be inlined. Prefer [`mint`](Self::try_intern), which inlines
    /// a single scalar instead of spending a slot on it — implementors must do
    /// that too, for the invariant above.
    fn intern(&mut self, text: &str) -> Result<Grapheme, GraphemeError>;

    /// Turn a source into a handle, using this context only if it must.
    ///
    /// Scalar sources come back without touching the context — no allocation,
    /// no dedup probe. A [`Grapheme`] source passes through unchanged, which is
    /// what makes re-minting a handle idempotent.
    #[inline]
    fn try_intern(&mut self, source: impl GraphemeSource) -> Result<Grapheme, GraphemeError>
    where
        Self: Sized,
    {
        if let Some(glyph) = source.try_grapheme() {
            return Ok(glyph);
        }
        match source.glyph() {
            Some(text) => self.intern(text.as_str()),
            None => Ok(Grapheme::BLANK),
        }
    }
}

impl<C: GraphemeContextMut + ?Sized> GraphemeContextMut for &mut C {
    #[inline]
    fn intern(&mut self, text: &str) -> Result<Grapheme, GraphemeError> {
        (**self).intern(text)
    }
}

impl<C: GraphemeContext + ?Sized> GraphemeContext for &C {
    #[inline]
    fn get(&self, glyph: Grapheme) -> Option<Glyph<'_>> {
        (**self).get(glyph)
    }

    #[inline]
    fn len(&self) -> usize {
        (**self).len()
    }
}

impl<C: GraphemeContext + ?Sized> GraphemeContext for &mut C {
    #[inline]
    fn get(&self, glyph: Grapheme) -> Option<Glyph<'_>> {
        (**self).get(glyph)
    }

    #[inline]
    fn len(&self) -> usize {
        (**self).len()
    }
}

/// The "no arena" context: every scalar resolves, nothing can be stored.
///
/// This is not a failure mode. An inline glyph needs no storage at all, so the
/// only thing this refuses is text that would genuinely have to be allocated —
/// and a [`Glyphs`](crate::Graphemes) built without a context is exactly "render
/// what fits in a handle".
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Null;

impl GraphemeContextMut for Null {
    #[inline]
    fn intern(&mut self, _text: &str) -> Result<Grapheme, GraphemeError> {
        Err(GraphemeError::NeedsArena)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Null};

    const FAMILY: &str = "👨\u{200D}👩";

    #[test]
    fn works_through_dyn() {
        let mut arena = Arena::new();
        let ctx: &mut dyn GraphemeContextMut = &mut arena;

        // `insert` is generic over its argument and therefore `Self: Sized`;
        // the object-safe primitive is `intern`.
        let scalar = ctx.intern("A").unwrap();
        let interned = ctx.intern(FAMILY).unwrap();

        assert!(scalar.is_scalar());
        assert!(interned.is_stored());

        let ctx: &dyn GraphemeContext = &arena;
        assert_eq!(ctx.get(scalar).unwrap(), "A");
        assert_eq!(ctx.get(interned).unwrap(), FAMILY);
        assert_eq!(ctx.len(), 1, "only the interned cluster is stored");
    }

    /// The primitive is unconditional in the sense that it always stores what
    /// genuinely needs storing — but a scalar is not that, whichever door it
    /// came in through.
    #[test]
    fn interning_a_scalar_still_yields_the_scalar_glyph() {
        let mut arena = Arena::new();
        let interned = arena.intern("中").unwrap();

        assert_eq!(interned, Grapheme::from_char('中'));
        assert!(interned.is_scalar());
        assert!(arena.is_empty());
    }

    #[test]
    fn a_borrowed_context_is_a_context() {
        let mut arena = Arena::new();
        let ctx = &mut arena;
        let glyph = ctx.try_intern(FAMILY).unwrap();

        assert!(glyph.is_stored());
        assert_eq!(ctx.get(glyph).unwrap(), FAMILY);
        assert_eq!(arena.len(), 1);
    }

    #[test]
    fn no_arena_refuses_only_what_needs_allocating() {
        let mut ctx = Null;
        assert_eq!(ctx.try_intern('中').unwrap(), Grapheme::from_char('中'));
        assert_eq!(ctx.try_intern(FAMILY), Err(GraphemeError::NeedsArena));
    }

    #[test]
    fn a_dangling_slot_does_not_resolve() {
        let arena = Arena::new();
        let bogus = Grapheme::from_u32(1 << 31 | 7);
        assert_eq!(arena.get(bogus), None);
        assert!(!arena.contains(bogus));
        assert_eq!(arena.get_or(bogus, "?"), "?");
    }
}
