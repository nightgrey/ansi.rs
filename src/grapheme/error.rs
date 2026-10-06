use super::Arena;
use thiserror::Error;

/// Three ways turning text into a [`Grapheme`](super::Grapheme) can fail.
///
/// `OutOfBounds` / `AlreadyFreed` / `NotFound` / `InvalidOperation` used to live
/// here; all four described a free list the arena no longer has (see [`Arena`]
/// on why it is append-only), and none had a call site.
#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum GraphemeError {
    /// The source needs an arena: it is a multi-scalar cluster, and only single
    /// scalars fit inline. `len` is the source's byte length when known.
    ///
    /// This is a routing signal rather than a failure — the caller's next move
    /// is [`Arena::insert`].
    #[error("cluster needs an arena ({len:?} bytes)")]
    AllocationRequested { len: usize },

    /// The cluster is longer than [`Arena::MAX_LEN`] — the ZWJ-bomb guard.
    #[error(
        "cluster of {len} bytes exceeds the arena's maximum ({} bytes)",
        Arena::MAX_LEN
    )]
    AllocationTooLarge { len: usize },

    /// The arena has run out of slots or byte offsets and cannot grow further.
    #[error("arena capacity exceeded")]
    ArenaOverflow,
}
