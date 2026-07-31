use thiserror::Error;

use crate::DrawingContextError;

#[derive(Debug, Error)]
pub enum Error {
    /// A layer's `paint` failed.
    #[error(transparent)]
    Draw(#[from] DrawingContextError),

    /// The encoder could not reach the terminal.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
