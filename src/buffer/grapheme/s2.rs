use crate::{Columns, Grapheme, GraphemeContextMut, GraphemeSource, Graphemes, Null, TryGraphemes};

pub trait IntoGraphemeSources2 {
    type IntoIter: Iterator<Item: GraphemeSource>;
    fn into_grapheme_sources(self) -> Self::IntoIter;
}
pub trait GraphemeSources2: IntoGraphemeSources2 {
    /// Encode `self` into glyphs, one per source, dropping control characters.
    ///
    /// This is the best-effort door: a cluster that needs an arena and has none
    /// is substituted with [`Glyph::REPLACEMENT`](crate::Grapheme::REPLACEMENT), so
    /// a row's columns stay aligned. Use [`try_glyphs`](Self::try_graphemes) to see
    /// the errors, or [`with_arena`](Self::with_arena) to intern them.
    #[inline]
    fn graphemes(self) -> Graphemes<impl Iterator<Item: GraphemeSource>>
    where
        Self: Sized,
    {
        Graphemes::from_raw_parts(self.into_grapheme_sources(), Null)
    }

    /// [`glyphs`](Self::graphemes), with the errors surfaced.
    #[inline]
    fn try_graphemes(self) -> TryGraphemes<impl Iterator<Item: GraphemeSource>>
    where
        Self: Sized,
    {
        self.graphemes().fallible()
    }

    /// Returns an iterator over the columns.
    fn columns(self) -> Columns<impl Iterator<Item = Grapheme>>
    where
        Self: Sized,
    {
        Columns::new(self.graphemes())
    }

    /// Encode `self` into glyphs, interning what needs an arena.
    ///
    /// `arena` is taken by value, so `&mut arena` works (a `&mut C` is itself an
    /// [`GraphemeContextMut`]) and the borrow lives exactly as long as the iterator does.
    ///
    /// ```
    /// # use kosmos::{Arena, GraphemeSources};
    /// let mut arena = Arena::new();
    /// for glyph in "👨\u{200D}👩".with_arena(&mut arena) {
    ///     assert!(glyph.is_stored());
    /// }
    /// ```
    #[inline]
    fn with_arena<A: GraphemeContextMut>(
        self,
        arena: A,
    ) -> Graphemes<impl Iterator<Item: GraphemeSource>, A>
    where
        Self: Sized,
    {
        Graphemes::from_raw_parts(self.into_grapheme_sources(), arena)
    }
}
