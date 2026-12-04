use crate::{AsCluster, Cluster, Context, Grapheme, GraphemeError, Source};

/// The "no arena" context: every scalar resolves, nothing can be stored.
///
/// This is not a failure mode. An inline glyph needs no storage at all, so the
/// only thing this refuses is text that would genuinely have to be allocated —
/// and a [`Glyphs`](crate::Lossy) built without a context is exactly "render
/// what fits in a handle".
#[derive(Default, Debug, Clone, PartialEq, Eq)]
#[repr(transparent)]
pub struct Null;

impl Context for Null {
    fn try_insert(&mut self, source: impl Source) -> Result<Grapheme, GraphemeError> {
        source.grapheme()
    }
    #[inline]
    fn try_resolve(&self, grapheme: Grapheme) -> Option<Cluster<'_>> {
        grapheme.as_cluster()
    }
    #[inline]
    fn try_allocate(&mut self, _text: &str) -> Result<Grapheme, GraphemeError> {
        Err(GraphemeError::RequiresContext)
    }
}
