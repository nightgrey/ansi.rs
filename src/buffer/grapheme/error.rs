use thiserror::Error;

use super::Arena;

/// The three ways a context can refuse to intern a cluster.
#[derive(Debug, Error, PartialEq, Eq, Clone, Copy)]
pub enum GraphemeError {
    #[error("resulting grapheme would be empty")]
    Empty,
    #[error("grapheme source consists of multiple graphemes")]
    One,
    #[error("context is required")]
    RequiresContext,
    #[error("{len} bytes exceeds the contexts's maximum ({} bytes)", Arena::MAX)]
    TooLong { len: usize },
    #[error("context capacity exceeded")]
    Full,
    #[error("invalid input")]
    Input,
}
