use crate::{Classifiable, Grapheme, GraphemeContextMut, IntoSources, Source};
use std::iter::FusedIterator;

#[derive(Debug, Clone, Copy)]
enum State {
    Idle,
    Continuation(u8),
}

/// An iterator handling column cells.
///
/// Handles column width and continuations.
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
pub struct Columns<I: Iterator<Item: Source>> {
    /// The glyphs being expanded.
    inner: I,
    /// What the next call has left to emit.
    state: State,
    /// Column index of the next cell to yield.
    pos: usize,
}

impl<I: Iterator<Item: Source>> Columns<I> {
    #[inline]
    pub(crate) const fn from_raw_parts(iter: I) -> Columns<I> {
        Self {
            inner: iter,
            state: State::Idle,
            pos: 0,
        }
    }
    pub fn new<U>(inner: U) -> Self
    where
        U: IntoIterator<IntoIter = I>,
    {
        Self {
            inner: inner.into_iter(),
            state: State::Idle,
            pos: 0,
        }
    }

    pub fn limit(self, limit: usize) -> Limit<I> {
        Limit { inner: self, limit }
    }
}

impl<I: Iterator<Item: Source>> Iterator for Columns<I> {
    type Item = Grapheme;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            return match self.state {
                State::Idle => {
                    let grapheme = self.inner.next()?.try_grapheme().ok()?;
                    if grapheme.is_control() {
                        continue;
                    }
                    let column_width = grapheme.column_width();
                    self.pos = self.pos.saturating_add(column_width as usize);
                    // Continuation cells needed after this one.
                    self.state = State::Continuation(column_width.saturating_sub(1));
                    Some(grapheme)
                }
                State::Continuation(remaining) => {
                    if remaining == 0 {
                        // All continuations emitted; go back to Idle.
                        self.state = State::Idle;
                        continue;
                    }

                    self.pos = self.pos.saturating_add(1);
                    self.state = State::Continuation(remaining.saturating_sub(1));
                    Some(Grapheme::CONTINUATION)
                }
            };
        }
    }
}

// If the underlying iterator is fused, we can also be fused.
impl<I: Iterator<Item: Source> + FusedIterator> FusedIterator for Columns<I> {}
impl<I: Iterator<Item: Source>> IntoSources for Columns<I> {
    type IntoSources = Self;
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}

#[derive(Debug, Clone)]
pub struct Limit<I: Iterator<Item: Source>> {
    inner: Columns<I>,
    limit: usize,
}

impl<I: Iterator<Item: Source>> Limit<I> {
    pub fn new<U>(columns: Columns<I>, limit: usize) -> Self {
        Self {
            inner: columns,
            limit,
        }
    }
}

impl<I: Iterator<Item: Source>> Iterator for Limit<I> {
    type Item = Grapheme;

    fn next(&mut self) -> Option<Self::Item> {
        let grapheme = self.inner.next()?;
        if self.inner.pos > self.limit {
            return None;
        }
        Some(grapheme)
    }
}
impl<I: FusedIterator<Item: Source>> FusedIterator for Limit<I> {}
impl<I: Iterator<Item: Source>> IntoSources for Limit<I> {
    type IntoSources = Self;
    fn into_sources(self) -> Self::IntoSources {
        self
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContextMut};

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
        let cells: Vec<_> = Columns::new([Grapheme::from('\u{0301}')]).collect();
        assert_eq!(cells, [(Grapheme::from('\u{0301}'))]);
    }
}
