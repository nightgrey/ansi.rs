use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid")]
    Invalid,
    #[error("Draw")]
    Draw,
    #[error("Paint")]
    Paint,
    #[error("Measure")]
    Measure,
    #[error("Encode")]
    Encode,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Error::Encode
    }
}