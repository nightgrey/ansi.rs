use crate::{Cluster, Grapheme, GraphemeContext, GraphemeContextMut, GraphemeError};

/// The "no arena" context: every scalar resolves, nothing can be stored.
///
/// This is not a failure mode. An inline glyph needs no storage at all, so the
/// only thing this refuses is text that would genuinely have to be allocated —
/// and a [`Glyphs`](crate::Graphemes) built without a context is exactly "render
/// what fits in a handle".
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Null;

impl GraphemeContext for Null {
    fn get(&self, glyph: Grapheme) -> Option<Cluster<'_>> {
        glyph.as_glyph()
    }
}
impl GraphemeContextMut for Null {
    #[inline]
    fn allocate(&mut self, _text: &str) -> Result<Grapheme, GraphemeError> {
        Err(GraphemeError::RequiresContext)
    }
}
