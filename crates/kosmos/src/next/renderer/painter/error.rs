use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PainterError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("failed to draw character")]
    Char,
    #[error("failed to draw text")]
    Text,
    #[error("failed to draw")]
    Draw,
    #[error("other error")]
    Other,
}
