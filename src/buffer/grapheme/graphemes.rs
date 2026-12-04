use crate::{
    Classification, Context, Grapheme, GraphemeError, Input, Null, Output, Outputs, Source, Sources,
};
use std::iter::FusedIterator;

pub trait TryGraphemes: Iterator<Item = Result<Grapheme, GraphemeError>> + Sized {
    fn unwrap_or(self, default: Grapheme) -> UnwrapOr<Self> {
        UnwrapOr::new(self, default)
    }
    fn unwrap_or_replacement(self) -> UnwrapOr<Self> {
        self.unwrap_or(Grapheme::REPLACEMENT)
    }
    fn unwrap_or_skip(self) -> UnwrapOrSkip<Self> {
        UnwrapOrSkip::new(self)
    }
    fn columns(self) -> Columns<UnwrapOrSkip<Self>> {
        Columns::new(self.unwrap_or_skip())
    }
}
impl<I: Iterator<Item = Result<Grapheme, GraphemeError>>> TryGraphemes for I {}

pub trait Graphemes: Iterator<Item = Grapheme> + Sized {
    fn columns(self) -> Columns<Self> {
        Columns::new(self)
    }
}
impl<I: Iterator<Item = Grapheme>> Graphemes for I {}

/// A trait for retrieving the inner [`Self::Sources`] of an iterator.
pub trait GraphemeSources {
    type Sources: Sources;
    fn sources(self) -> Self::Sources;
}

#[derive(Debug, Clone)]
pub struct Process<S: Sources, Ctx: Context = Null> {
    pub(crate) inner: S,
    pub(crate) context: Ctx,
}
impl<S: Sources> Process<S> {
    pub fn new(sources: impl IntoIterator<IntoIter = S>) -> Process<S> {
        Self {
            inner: sources.into_iter(),
            context: Null,
        }
    }
}
impl<S: Sources, Ctx: Context> Process<S, Ctx> {
    pub fn with<With: Context>(self, context: With) -> Process<S, With> {
        Process {
            inner: self.inner,
            context,
        }
    }
}

impl<S: Sources, Ctx: Context> Iterator for Process<S, Ctx> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.context.try_insert(self.inner.next()?))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}
impl<S: Sources + ExactSizeIterator, Ctx: Context> ExactSizeIterator for Process<S, Ctx> {}
impl<S: Sources, Ctx: Context> GraphemeSources for Process<S, Ctx> {
    type Sources = S;
    fn sources(self) -> Self::Sources {
        self.inner
    }
}
#[derive(Debug, Clone)]
pub struct UnwrapOr<S> {
    inner: S,
    default: Grapheme,
}

impl<S: Outputs> UnwrapOr<S> {
    pub fn new(sources: impl IntoIterator<IntoIter = S>, default: Grapheme) -> Self {
        Self {
            inner: sources.into_iter(),
            default,
        }
    }
}

impl<I: Outputs> Iterator for UnwrapOr<I> {
    type Item = Grapheme;
    fn next(&mut self) -> Option<Self::Item> {
        match self.inner.next()?.grapheme() {
            (Ok(grapheme)) => Some(grapheme),
            (Err(_)) => Some(self.default),
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S: Outputs + FusedIterator> FusedIterator for UnwrapOr<S> {}
impl<S: Outputs + ExactSizeIterator> ExactSizeIterator for UnwrapOr<S> {}

impl<S: Outputs> GraphemeSources for UnwrapOr<S> {
    type Sources = S;
    fn sources(self) -> Self::Sources {
        self.inner
    }
}
#[derive(Debug, Clone)]
#[repr(transparent)]
pub struct UnwrapOrSkip<S> {
    inner: S,
}

impl<S: Outputs> UnwrapOrSkip<S> {
    pub fn new(sources: impl IntoIterator<IntoIter = S>) -> Self {
        Self {
            inner: sources.into_iter(),
        }
    }
}

impl<I: Outputs> Iterator for UnwrapOrSkip<I> {
    type Item = Grapheme;
    fn next(&mut self) -> Option<Self::Item> {
        match self.inner.next()?.grapheme() {
            (Ok(grapheme)) => Some(grapheme),
            (Err(_)) => None,
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S: Outputs + ExactSizeIterator> ExactSizeIterator for UnwrapOrSkip<S> {}
impl<S: Outputs> GraphemeSources for UnwrapOrSkip<S> {
    type Sources = S;
    fn sources(self) -> Self::Sources {
        self.inner
    }
}
/// A column cell and continuation-aware iterator over graphemes.
///
/// # Examples
///
/// ```
/// # use kosmos::{Columns, Grapheme};
/// let graphemes = [Grapheme::from('中'), Grapheme::from('a')];
/// let cells: Vec<_> = Columns::new(graphemes).collect();
///
/// // A wide grapheme expands into a leading cell and a continuation cell.
/// assert_eq!(
///     cells,
///     [Grapheme::from('中'), Grapheme::CONTINUATION, Grapheme::from('a')]
/// );
/// ```
#[derive(Debug, Clone)]
pub struct Columns<S> {
    /// The glyphs being expanded.
    inner: S,
    /// What the next call has left to emit.
    state: ColumnState,
}

#[derive(Debug, Clone, Copy)]
enum ColumnState {
    Idle,
    Continuation(u8),
}

impl<S: Graphemes> Columns<S> {
    pub fn new(sources: impl IntoIterator<IntoIter = S>) -> Self {
        Self {
            inner: sources.into_iter(),
            state: ColumnState::Idle,
        }
    }
}

impl<S: Graphemes> Iterator for Columns<S> {
    type Item = Grapheme;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            return match self.state {
                ColumnState::Idle => {
                    let grapheme = self.inner.next()?;
                    if grapheme.is_control() {
                        continue;
                    }
                    let column_width = grapheme.column_width();
                    // Continuation cells needed after this one.
                    self.state = ColumnState::Continuation(column_width.saturating_sub(1));
                    Some(grapheme)
                }
                ColumnState::Continuation(remaining) => {
                    if remaining == 0 {
                        // All continuations emitted; go back to Idle.
                        self.state = ColumnState::Idle;
                        continue;
                    }
                    self.state = ColumnState::Continuation(remaining.saturating_sub(1));
                    Some(Grapheme::CONTINUATION)
                }
            };
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }
}

impl<S: Graphemes> GraphemeSources for Columns<S> {
    type Sources = S;
    fn sources(self) -> Self::Sources {
        self.inner
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Context, Graphemes};

    #[test]
    fn narrow_glyphs_take_one_column_each() {
        let cells: Vec<_> = Columns::new([Grapheme::from('a'), Grapheme::from('b')]).collect();
        assert_eq!(cells, [(Grapheme::from('a')), (Grapheme::from('b'))]);
    }

    #[test]
    fn wide_glyphs_take_their_continuations() {
        let cells: Vec<_> = Columns::new([Grapheme::from('中'), Grapheme::from('a')]).collect();
        assert_eq!(
            cells,
            [
                (Grapheme::from('中')),
                (Grapheme::CONTINUATION),
                (Grapheme::from('a')),
            ]
        );
    }

    #[test]
    fn enumeration_with_wide_glyphs() {
        let mut arena = Arena::new();
        let grapheme = arena.insert("👩🏿");
        let cells: Vec<_> = [grapheme, Grapheme::from('b')]
            .into_iter()
            .columns()
            .enumerate()
            .collect();
        assert_eq!(
            cells,
            [
                (0, grapheme),
                (1, Grapheme::CONTINUATION),
                (2, Grapheme::from('b')),
            ]
        );
    }

    #[test]
    fn zero_width_glyphs_still_claim_a_column() {
        let cells: Vec<_> = Columns::new(UnwrapOrSkip::new([Grapheme::from('\u{0301}')])).collect();
        assert_eq!(cells, [(Grapheme::from('\u{0301}'))]);
    }
}
