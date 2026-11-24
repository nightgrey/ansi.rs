use crate::{Glyph, Grapheme, GraphemeError, GraphemeSource};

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
/// let glyph = arena.try_insert("e\u{0301}");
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

/// Mutable grapheme context
///
/// # Examples
///
/// ```
/// # use kosmos::{Arena, Grapheme, GraphemeContextMut};
/// let mut context = Arena::new();
/// let family = context.try_insert("👨\u{200D}👩").unwrap();
/// assert!(family.is_extended());
///
/// // Through a trait object, for a context-agnostic sink.
/// let ctx: &mut dyn GraphemeContextMut = &mut context;
/// assert_eq!(ctx.try_insert("中").unwrap(), Grapheme::from('中'));
/// ```
pub trait GraphemeContextMut {
    /// Allocates the given cluster.
    fn allocate(&mut self, cluster: &str) -> Result<Grapheme, GraphemeError>;

    /// Inserts the given source and returns a [`Grapheme`] or [`Grapheme::REPLACEMENT`].
    ///
    /// Inline sources are returned without allocation.
    fn insert(&mut self, source: impl GraphemeSource) -> Grapheme
    {
        self.try_insert_or(source, Grapheme::REPLACEMENT)
    }

    /// Inserts the given source and returns a [`Grapheme`] or the given default.
    ///
    /// Inline sources are returned without allocation.
    fn try_insert_or(&mut self, source: impl GraphemeSource, default: Grapheme) -> Grapheme {
        self.try_insert(source).unwrap_or(default)
    }

    /// Inserts the given source and returns a [`Grapheme`].
    ///
    /// Inline sources are returned without allocation.
    #[inline]
    fn try_insert(&mut self, source: impl GraphemeSource) -> Result<Grapheme, GraphemeError> {
        match source.try_grapheme() {
            Ok(grapheme) => Ok(grapheme),
            Err(GraphemeError::RequiresContext) => match source.glyph() {
                Some(glyph) => self.allocate(glyph.as_str()),
                None => Ok(Grapheme::EMPTY),
            },
            error => error,
        }
    }
}

impl<C: GraphemeContextMut + ?Sized> GraphemeContextMut for &mut C {
    #[inline]
    fn allocate(&mut self, text: &str) -> Result<Grapheme, GraphemeError> {
        (**self).allocate(text)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Null};

    const FAMILY: &str = "👨\u{200D}👩";

    // #[test]
    // fn works_through_dyn() {
    //     let mut arena = Arena::new();
    //     let ctx: &mut dyn GraphemeContextMut = &mut arena;
    //
    //     // `insert` is generic over its argument and therefore `Self: Sized`;
    //     // the object-safe primitive is `intern`.
    //     let scalar = ctx.try_insert("A").unwrap();
    //     let interned = ctx.try_insert(FAMILY).unwrap();
    //
    //     assert!(scalar.is_inline());
    //     assert!(interned.is_extended());
    //
    //     let ctx: &dyn GraphemeContext = &arena;
    //     assert_eq!(ctx.get(scalar).unwrap(), "A");
    //     assert_eq!(ctx.get(interned).unwrap(), FAMILY);
    //     assert_eq!(ctx.len(), 1, "only the interned cluster is stored");
    // }

    /// The primitive is unconditional in the sense that it always stores what
    /// genuinely needs storing — but a scalar is not that, whichever door it
    /// came in through.
    #[test]
    fn interning_a_scalar_still_yields_the_scalar_glyph() {
        let mut arena = Arena::new();
        let interned = arena.try_insert("中").unwrap();

        assert_eq!(interned, Grapheme::from('中'));
        assert!(interned.is_inline());
        assert!(arena.is_empty());
    }

    #[test]
    fn a_borrowed_context_is_a_context() {
        let mut arena = Arena::new();
        let ctx = &mut arena;
        let glyph = ctx.try_insert(FAMILY).unwrap();

        assert!(glyph.is_extended());
        assert_eq!(ctx.get(glyph).unwrap(), FAMILY);
        assert_eq!(arena.len(), 1);
    }

    #[test]
    fn no_arena_refuses_only_what_needs_allocating() {
        let mut ctx = Null;
        assert_eq!(ctx.try_insert('中').unwrap(), Grapheme::from('中'));
        assert_eq!(ctx.try_insert(FAMILY), Err(GraphemeError::RequiresContext));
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
