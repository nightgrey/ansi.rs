use crate::{Context, Grapheme, GraphemeError, IntoSources, Null, Sources};
use std::iter::FusedIterator;

#[derive(Debug, Clone)]
pub struct Graphemes<S: Sources, Ctx: Context = Null> {
    inner: S,
    context: Ctx,
}
impl<S: Sources> Graphemes<S> {
    pub fn new(sources: impl IntoIterator<IntoIter = S>) -> Self {
        Self {
            inner: sources.into_iter(),
            context: Null,
        }
    }
}
impl<S: Sources, Ctx: Context> Graphemes<S, Ctx> {
    pub fn with<T: Context>(self, context: T) -> Graphemes<S, T> {
        Graphemes {
            inner: self.inner,
            context,
        }
    }
}
impl<S: Sources, Ctx: Context> Iterator for Graphemes<S, Ctx> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.context.try_insert(self.inner.next()?))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}
impl<S: Sources + ExactSizeIterator, Ctx: Context> ExactSizeIterator for Graphemes<S, Ctx> {}
impl<S: Sources, Ctx: Context> IntoSources for Graphemes<S, Ctx> {
    type IntoSources = S;
    fn into_sources(self) -> Self::IntoSources {
        self.inner
    }
}
#[derive(Debug, Clone)]
pub struct UnwrapOr<S: Sources> {
    inner: S,
    default: Grapheme,
}

impl<S: Sources> UnwrapOr<S> {
    pub fn new(sources: impl IntoIterator<IntoIter = S>, default: Grapheme) -> Self {
        Self {
            inner: sources.into_iter(),
            default,
        }
    }
}

impl<I: Sources> Iterator for UnwrapOr<I> {
    type Item = Grapheme;
    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next_grapheme_or(self.default)
    }
}

impl<S: Sources + FusedIterator> FusedIterator for UnwrapOr<S> {}
impl<S: Sources + ExactSizeIterator> ExactSizeIterator for UnwrapOr<S> {}
impl<S: Sources> IntoSources for UnwrapOr<S> {
    type IntoSources = Self;
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}
