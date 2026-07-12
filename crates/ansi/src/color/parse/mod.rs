use std::io;
use thiserror::Error;
use crate::Color;
use crate::parser::{AccumulatingParameters, Action, InlineParser, State};

/// Parse error with byte offset information.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseColorError {
    #[error("The input is empty")]
    Empty,
    #[error("Unknown color format prefix")]
    UnknownFormat,
    #[error("invalid hex value at offset {offset}")]
    InvalidHex { offset: usize },
    #[error("invalid # color length: {len} (expected 3, 6, 9, or 12)")]
    InvalidSharpLength { len: usize },
    #[error("Missing color component")]
    MissingComponent,
    #[error("Too many color components")]
    TooManyComponents,
    #[error("invalid floating-point value at offset {offset}")]
    InvalidFloat { offset: usize },
    #[error("Floating-point value out of range")]
    OutOfRange,
}

/// Error type for encoding X11 color specifications.
#[derive(Debug, Error)]
pub enum EncodeError {
    #[error("Buffer overflow - not enough space to write encoded data.")]
    BufferOverflow(usize),
    #[error("I/O error during encoding.")]
    IoError(io::Error),
}




// impl FromStr for Color {
//     type Err = ParseColorError;
//     fn from_str(s: &str) -> Result<Self, Self::Err> {
//
//         let s = s.trim().as_bytes();
//
//         // RGB (hex)
//         if s.starts_with(b"#") {
//
//         }
//
//         // ANSI attributes
//         if s.contains(&b';') {
//             let mut parser = InlineParser::new(s).with(State::CsiParam);
//
//             let mut params = AccumulatingParameters::<6>::default();
//
//             parser.try_fold(Color::None, |acc, transition| {
//                 if false {
//                     return Err(ParseColorError::Empty);
//                 }
//                 match transition.action {
//                     Action::Param => match transition.byte() {
//                         b'0'..=b'9' => {}
//                         b':' => {}
//                         b';' => {}
//
//                         _ => {}
//                     },
//                     _ => {}
//                 }
//
//                 Ok(acc)
//             }).expect("TODO: panic message");
//         }
//
//         Ok(Color::None)
//
//
//     }
// }