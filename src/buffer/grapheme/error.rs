use thiserror::Error;

use super::Arena;

/// The three ways a context can refuse to intern a cluster.
#[derive(Debug, Error, PartialEq, Eq, Clone, Copy)]
pub enum GraphemeError {
    #[error("grapheme is empty")]
    None,
    #[error("grapheme source consists of multiple graphemes")]
    Multiples,
    #[error("context is required")]
    RequiresContext,
    #[error("{len} bytes exceeds the contexts's maximum ({} bytes)", Arena::MAX)]
    TooLong { len: usize },
    #[error("context capacity exceeded")]
    Full,
}
