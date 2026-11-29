use crate::{Grapheme, GraphemeContextMut, GraphemeError, Source};
use std::iter::FusedIterator;
pub trait IntoGraphemes: Sized {}

#[derive(Debug, Clone)]
#[repr(transparent)]
pub struct Graphemes<I: Iterator<Item: Source>>(pub I);

impl<I: Iterator<Item: Source>> Iterator for Graphemes<I> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.0.next()?.grapheme())
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}
impl<I: FusedIterator<Item: Source>> FusedIterator for Graphemes<I> {}
impl<I: ExactSizeIterator<Item: Source>> ExactSizeIterator for Graphemes<I> {}

/// An iterator of [`Lossy`].
#[derive(Debug, Clone)]
pub struct Lossy<I: Iterator<Item: Source>>(pub I);

impl<I: Iterator<Item: Source>> Iterator for Lossy<I> {
    type Item = Grapheme;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.0.next()?.grapheme_or(Grapheme::REPLACEMENT))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}
impl<I: Iterator<Item: Source> + FusedIterator> FusedIterator for Lossy<I> {}
impl<I: Iterator<Item: Source> + ExactSizeIterator> ExactSizeIterator for Lossy<I> {}

#[derive(Debug, Clone)]
pub struct Context<I: Iterator<Item: Source>, C: GraphemeContextMut>(pub I, pub C);

impl<I: Iterator<Item: Source>, C: GraphemeContextMut> Iterator for Context<I, C> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.1.try_insert(self.0.next()?))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<I: FusedIterator<Item: Source>, C: GraphemeContextMut> FusedIterator for Context<I, C> {}
impl<I: ExactSizeIterator<Item: Source>, C: GraphemeContextMut> ExactSizeIterator
    for Context<I, C>
{
}
