use crate::{Context, Process, Source, Sources};

/// Any value that can be a [`Source`]
pub trait IntoGrapheme: Source {}
impl<I: Source> IntoGrapheme for I {}

/// Any iterator that can be converted into [`Sources`].
pub trait IntoGraphemes: IntoIterator<Item: Source> + Sized {
    fn graphemes(self) -> Process<Self::IntoIter> {
        Process::new(self.into_iter())
    }

    fn graphemes_with<Ctx: Context>(self, context: Ctx) -> Process<Self::IntoIter, Ctx> {
        Process::new(self.into_iter()).with(context)
    }
}
impl<I: IntoIterator<Item: Source>> IntoGraphemes for I {}
