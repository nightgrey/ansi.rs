use crate::{Grapheme, IntoSources, Source};
use std::iter::FusedIterator;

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
/// assert_eq!(
///     cells,
///     [
///         (0, Grapheme::from('中')),
///         (1, Grapheme::CONTINUATION),
///         (2, Grapheme::from('a')),
///     ]
/// );
/// ```
#[derive(Debug, Clone)]
pub struct Columns<I> {
    /// The glyphs being expanded.
    inner: I,
    /// What the next call has left to emit.
    state: State,
    /// Column index of the next cell to yield.
    pos: usize,
}

#[derive(Debug, Clone, Copy)]
enum State {
    Idle,
    Continuation(u8),
}

impl<I: Iterator<Item = Grapheme>> Columns<I> {
    /// Expand any run of glyphs into columns.
    pub fn new<G: IntoSources<IntoSources = I>>(source: G) -> Columns<I> {
        Self {
            inner: source.sources(),
            state: State::Idle,
            pos: 0,
        }
    }
}

impl<I> Iterator for Columns<I>
where
    I: Iterator<Item = Grapheme>,
{
    type Item = Grapheme;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            return match self.state {
                State::Idle => {
                    let grapheme = self.inner.next()?;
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
impl<I> FusedIterator for Columns<I> where I: Iterator<Item = Grapheme> + FusedIterator {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContextMut, IntoSources};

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
        let cells: Vec<_> =
            Columns::new([grapheme, Grapheme::from('b')].graphemes().with(&mut arena))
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

    #[test]
    fn an_empty_run_is_empty() {
        assert_eq!(Columns::new([]).count(), 0);
    }
}
