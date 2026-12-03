use crate::{Classification, Context, Grapheme, IntoSources, Sources};
use std::iter::FusedIterator;

#[derive(Debug, Clone, Copy)]
enum ColumnState {
    Idle,
    Continuation(u8),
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
    /// Column index of the next cell to yield.
    pos: usize,
}

impl<S: Sources> Columns<S> {
    pub fn new(sources: S) -> Self {
        Self {
            inner: sources,
            state: ColumnState::Idle,
            pos: 0,
        }
    }
}

impl<I: Sources> Iterator for Columns<I> {
    type Item = Grapheme;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            return match self.state {
                ColumnState::Idle => {
                    let grapheme = self.inner.next_grapheme()?;
                    if grapheme.is_control() {
                        continue;
                    }
                    let column_width = grapheme.column_width();
                    self.pos = self.pos.saturating_add(column_width as usize);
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

                    self.pos = self.pos.saturating_add(1);
                    self.state = ColumnState::Continuation(remaining.saturating_sub(1));
                    Some(Grapheme::CONTINUATION)
                }
            };
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.inner.size_hint().1)
    }
}

impl<I: Sources> IntoSources for Columns<I> {
    type IntoSources = Self;
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

#[derive(Debug, Clone)]
pub struct Limit<S: Sources> {
    pub(crate) inner: Columns<S>,
    limit: usize,
}

impl<S: Sources> Limit<S> {
    pub fn new(columns: Columns<S>, limit: usize) -> Self {
        Self {
            inner: columns,
            limit,
        }
    }
}

impl<S: Sources> Iterator for Limit<S> {
    type Item = Grapheme;

    fn next(&mut self) -> Option<Self::Item> {
        let grapheme = self.inner.next()?;
        if self.inner.pos > self.limit {
            return None;
        }
        Some(grapheme)
    }
}
impl<S: Sources + FusedIterator> FusedIterator for Limit<S> {}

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
            .graphemes()
            .context(&mut arena)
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
