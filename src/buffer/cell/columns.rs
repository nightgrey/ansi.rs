//! Turning a run of glyphs into a run of grid columns.
//!
//! A wide glyph is one glyph and two cells. [`Columns`] is the iterator that
//! says so: it yields the glyph at its own column and a
//! [`Grapheme::CONTINUATION`] for every column after it. Sinks that address columns
//! absolutely (the display list) want this; sinks that consume a slice
//! (`CellsExt::write`) get the same expansion from [`CellsExt::put`].
//!
//! Controls are *not* filtered here: [`Glyphs`](crate::Graphemes) already drops
//! them, and a second filter would let the two sinks diverge.

use std::iter::FusedIterator;
use crate::Grapheme;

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
    source: I,
    /// What the next call has left to emit.
    state: State,
    /// Column index of the next cell to yield.
    pos: usize,
}

#[derive(Debug, Clone, Copy)]
enum State {
    Idle,
    Continuation { remaining: u8 },
}

impl<I> Columns<I>
where
    I: Iterator<Item =Grapheme>,
{
    /// Expand any run of glyphs into columns.
    pub fn new<S>(source: S) -> Self
    where
        S: IntoIterator<Item = Grapheme, IntoIter = I>,
    {
        Self {
            source: source.into_iter(),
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
            match self.state {
                State::Idle => {
                    let glyph = self.source.next()?;
                    let column_width = glyph.column_width();
                    self.pos = self.pos.saturating_add(column_width as usize);
                    // Continuation cells needed after this one.
                    self.state = State::Continuation {
                        remaining: column_width.saturating_sub(1),
                    };
                    return Some(glyph);
                }
                State::Continuation { remaining } => {
                    if remaining == 0 {
                        // All continuations emitted; go back to Idle.
                        self.state = State::Idle;
                        continue;
                    }

                    self.pos = self.pos.saturating_add(1);
                    self.state = State::Continuation {
                        remaining: remaining - 1,
                    };
                    return Some(Grapheme::CONTINUATION);
                }
            }
        }
    }
}

// If the underlying iterator is fused, we can also be fused.
impl<I> FusedIterator for Columns<I> where I: Iterator<Item =Grapheme> + FusedIterator {}

#[cfg(test)]
mod tests {
    use crate::{Arena, Graphemes, Source, Sourced, Sources};
    use super::*;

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
        let grapheme  = arena.insert("👩🏿");
        let cells: Vec<_> = Columns::new([grapheme, Grapheme::from('b')].with_arena(&mut arena)).enumerate().collect();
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
