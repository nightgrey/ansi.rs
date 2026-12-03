use crate::{
    Classification, Context, Grapheme, GraphemeError, GraphemeSource, IntoSources, Null, Source,
    Sources,
};
use std::iter::FusedIterator;

pub trait GraphemesIterator: Iterator<Item: GraphemeSource> + Sized {
    type Sources: Sources;
    fn sources(self) -> Self::Sources;

    fn with<Ctx: Context>(self, context: Ctx) -> Mint<Self::Sources, Ctx> {
        Mint {
            inner: self.sources(),
            context,
        }
    }

    fn unwrap_or(self, default: Grapheme) -> UnwrapOr<Self> {
        UnwrapOr::new(self, default)
    }

    fn unwrap_or_replacement(self) -> UnwrapOr<Self> {
        self.unwrap_or(Grapheme::REPLACEMENT)
    }

    fn columns(self) -> Columns<Self> {
        Columns::new(self)
    }
}

#[derive(Debug, Clone)]
pub struct Mint<S: Sources, Ctx: Context = Null> {
    pub(crate) inner: S,
    pub(crate) context: Ctx,
}
impl<S: Sources> Mint<S> {
    pub fn new(sources: impl IntoSources<IntoSources = S>) -> Self {
        Self {
            inner: sources.into_sources(),
            context: Null,
        }
    }
    pub fn with<Ctx: Context>(self, context: Ctx) -> Mint<S, Ctx> {
        Mint {
            inner: self.inner,
            context,
        }
    }
}
impl<S: Sources, Ctx: Context> Iterator for Mint<S, Ctx> {
    type Item = Result<Grapheme, GraphemeError>;
    fn next(&mut self) -> Option<Self::Item> {
        Some(self.context.try_insert(self.inner.next()?))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}
impl<S: Sources + ExactSizeIterator, Ctx: Context> ExactSizeIterator for Mint<S, Ctx> {}
impl<S: Sources, Ctx: Context> GraphemesIterator for Mint<S, Ctx> {
    type Sources = S;
    fn sources(self) -> Self::Sources {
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
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S: Sources + FusedIterator> FusedIterator for UnwrapOr<S> {}
impl<S: Sources + ExactSizeIterator> ExactSizeIterator for UnwrapOr<S> {}
impl<S: Sources> GraphemesIterator for UnwrapOr<S> {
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
pub struct Columns<S: Sources> {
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

impl<S: Iterator<Item: Source>> Columns<S> {
    pub fn new(sources: S) -> Self {
        Self {
            inner: sources,
            state: ColumnState::Idle,
        }
    }
}

impl<I: Iterator<Item: Source>> Iterator for Columns<I> {
    type Item = Grapheme;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            return match self.state {
                ColumnState::Idle => {
                    let grapheme = self.inner.next_grapheme_or_skip()?;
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
impl<S: Sources> GraphemesIterator for Columns<S> {
    type Sources = S;

    fn sources(self) -> Self::Sources {
        self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Context};

    #[test]
    fn narrow_glyphs_take_one_column_each() {
        let cells: Vec<_> =
            Columns::new([Grapheme::from('a'), Grapheme::from('b')].into_sources()).collect();
        assert_eq!(cells, [(Grapheme::from('a')), (Grapheme::from('b'))]);
    }

    #[test]
    fn wide_glyphs_take_their_continuations() {
        let cells: Vec<_> =
            Columns::new([Grapheme::from('中'), Grapheme::from('a')].into_sources()).collect();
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
            .into_sources()
            .graphemes()
            .with(&mut arena)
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
        let cells: Vec<_> = Columns::new([Grapheme::from('\u{0301}')].iter()).collect();
        assert_eq!(cells, [(Grapheme::from('\u{0301}'))]);
    }
}
