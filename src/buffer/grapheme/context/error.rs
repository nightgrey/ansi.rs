use thiserror::Error;

use super::Arena;

/// The three ways a context can refuse to intern a cluster.
///
/// Every variant is a genuine refusal, not a routing signal: the routing
/// question — "does this even need an arena?" — is answered by
/// [`Glyph::try_new`](crate::Grapheme::try_new) returning `Option`, so the common
/// path never matches on an error.
///
/// [`Arena`] can produce [`TooLong`](Self::TooLong) and [`Full`](Self::Full);
/// [`NeedsArena`](Self::NeedsArena) comes only from
/// [`NoArena`](crate::Null), a context with no storage at all.
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum GraphemeError {
    /// The chosen context has no storage for clusters — it is
    /// [`NoArena`](crate::Null), or a caller opted out of interning.
    #[error("this context cannot intern clusters")]
    NeedsArena,

    /// The cluster is longer than [`Arena::MAX_CLUSTER_BYTES`] — the ZWJ-bomb
    /// guard. A legitimate family emoji is 25 bytes; a synthesised sequence of
    /// combining marks is unbounded.
    #[error(
        "cluster of {len} bytes exceeds the arena's maximum ({} bytes)",
        Arena::MAX_CLUSTER_BYTES
    )]
    TooLong { len: usize },

    /// The arena has run out of slots or byte offsets and cannot grow further.
    #[error("arena capacity exceeded")]
    Full,
}
