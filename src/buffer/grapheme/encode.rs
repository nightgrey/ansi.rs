use crate::{Grapheme, GraphemeError};

pub trait Encode {
    type Output;
    fn encode(self) -> Self::Output;
}

impl Encode for char {
    type Output = Grapheme;
    fn encode(self) -> Self::Output {
        Grapheme::from(self)
    }
}

impl Encode for u8 {
    type Output = Grapheme;
    fn encode(self) -> Self::Output {
        Grapheme::from(self)
    }
}

impl Encode for &str {
    type Output = Result<Grapheme, GraphemeError>;
    fn encode(self) -> Self::Output {
        Grapheme::try_from(self)
    }
}
impl Encode for Option<Grapheme> {
    type Output = Option<Grapheme>;
    fn encode(self) -> Self::Output {
        self
    }
}