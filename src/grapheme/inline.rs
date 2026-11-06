use crate::{Cluster, Grapheme, GraphemeContext, GraphemeContextMut, GraphemeError};

/// Null context for pure inline paths.
///
/// Not a failure mode: an inline handle needs no storage at all, so this
/// resolves every scalar and only refuses what would genuinely have to be
/// allocated.
#[derive(Default, Debug, Clone, Copy)]
pub struct Inline;

impl GraphemeContext for Inline {
    #[inline]
    fn get(&self, grapheme: Grapheme) -> Option<Cluster<'_>> {
        grapheme.as_cluster()
    }

    #[inline]
    fn len(&self) -> usize {
        0
    }
}

impl GraphemeContextMut for Inline {
    #[inline]
    fn try_intern(&mut self, cluster: &str) -> Result<Grapheme, GraphemeError> {
        Err(GraphemeError::AllocationRequested { len: cluster.len() })
    }
}
