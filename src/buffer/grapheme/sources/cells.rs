use crate::Grapheme;
use std::iter::FusedIterator;

/// Iterator that flattens graphemes into individual cells.
///
/// Each input `Grapheme` occupies `column_width()` cells. The first cell is the
/// grapheme itself, the remaining cells are `Grapheme::CONTINUATION`.
pub struct Flatten<I> {
    /// The graphemes being flattened.
    source: I,
    /// Whether continuation cells are still being emitted.
    state: State,
    /// Column index of the next cell to yield.
    pos: usize,
}

enum State {
    Idle,
    Continuation { remaining: u8 },
}

impl<I> Flatten<I>
where
    I: Iterator<Item = Grapheme>,
{
    /// Create a `Cells` iterator from any source of `Grapheme`s.
    pub fn new<S>(source: S) -> Self
    where
        S: IntoIterator<Item = Grapheme, IntoIter = I>,
    {
        Flatten {
            source: source.into_iter(),
            state: State::Idle,
            pos: 0,
        }
    }
}

impl<I> Iterator for Flatten<I>
where
    I: Iterator<Item = Grapheme>,
{
    type Item = (usize, Grapheme);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match self.state {
                State::Idle => {
                    // Get the next grapheme from the underlying source.
                    let grapheme = self.source.next()?;
                    let width = grapheme.column_width();
                    // Continuation cells needed after the first one.
                    let remaining = width.saturating_sub(1);
                    let pos = self.pos;
                    self.pos += 1;
                    self.state = State::Continuation { remaining };
                    return Some((pos, grapheme));
                }
                State::Continuation { remaining } => {
                    if remaining > 0 {
                        let pos = self.pos;
                        self.pos += 1;
                        self.state = State::Continuation {
                            remaining: remaining - 1,
                        };
                        return Some((pos, Grapheme::CONTINUATION));
                    } else {
                        // All continuations emitted; go back to Idle.
                        self.state = State::Idle;
                    }
                }
            }
        }
    }
}

// If the underlying iterator is fused, we can also be fused.
impl<I> FusedIterator for Flatten<I> where I: Iterator<Item = Grapheme> + FusedIterator {}
