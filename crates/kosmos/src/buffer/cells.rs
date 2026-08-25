use crate::{Cell, Grapheme, IntoSources};
use ansi::Style;
use std::iter::FusedIterator;

/// Extension trait on `[Cell]` replacing the static `Cells` namespace.
pub trait CellsExt {
    /// Write sources left to right, one grapheme per column span.
    ///
    /// Takes sources rather than handles so the ordinary call site is
    /// `row.write("text", None)`. To render clusters that need an arena, hand it
    /// a [`Graphemes`](crate::Encoded) with a context attached — the context
    /// rides along with the sources, which is why there is no `ctx` parameter
    /// here:
    ///
    /// ```
    /// # use kosmos::{Arena, Cell, CellsExt, Encoded};
    /// # let mut arena = Arena::new();
    /// let mut row = [Cell::EMPTY; 8];
    /// row.write(Encoded::extended("e\u{0301}!", &mut arena), None);
    /// ```
    ///
    /// Stops as soon as the row is exhausted, so text wider than the space is
    /// clipped; a grapheme straddling the edge is written with its continuation
    /// cells truncated. Returns the column span actually written.
    fn write<S: IntoSources<K>, K>(&mut self, sources: S, style: Option<Style>) -> usize;

    fn write_grapheme(&mut self, grapheme: Grapheme, style: Option<Style>) -> usize;

    /// The row's graphemes: the base cell of each, in column order.
    ///
    /// Deliberately **not** called `iter`. It was, and the name was
    /// unreachable: `<[T]>::iter` is an inherent method, inherent methods win
    /// over trait methods, so every `row.iter()` in the crate resolved to the
    /// plain cell iterator — continuations and all — while reading as though it
    /// skipped them.
    fn graphemes(&self) -> Cells<'_>;

    /// Index of the last cell that must be **drawn**, or `None` when the row is
    /// entirely blank — what trims trailing blanks before an erase-to-end.
    ///
    /// A cleared cell carrying a style (a background, say) still has to be
    /// painted, so the test is `!is_empty`, which asks about glyph *and* style.
    /// Answering with the last *blank* instead is the opposite answer
    /// everywhere it matters.
    ///
    /// The answer is a **cell index**, which in a row is the column. Both edges
    /// used to be `position`/`rposition` over [`iter`](Self::iter), whose index
    /// counts *yielded graphemes* — and that iterator skips continuation cells,
    /// so every column after the row's first wide grapheme came back short by
    /// one per continuation.
    fn right_edge(&self) -> Option<usize>;

    /// Index of the first cell that must be drawn — [`right_edge`](Self::right_edge)
    /// from the other end.
    fn left_edge(&self) -> Option<usize>;
}

impl CellsExt for [Cell] {
    #[inline]
    fn write<S: IntoSources<K>, K>(&mut self, sources: S, style: Option<Style>) -> usize {
        let mut cells = &mut *self;
        let mut written = 0;

        for grapheme in sources.encode() {
            if cells.is_empty() {
                break;
            }

            let n = CellsExt::write_grapheme(cells, grapheme, style);
            cells = &mut cells[n..];
            written += n;
        }

        written
    }

    #[inline]
    fn write_grapheme(&mut self, grapheme: Grapheme, style: Option<Style>) -> usize {
        let width = grapheme.column_width() as usize;
        let Some((cell, rest)) = self.split_first_mut() else {
            return 0;
        };

        cell.set(grapheme);
        if let Some(s) = style {
            cell.style = s;
        }

        let mut written = 1;
        for cont in rest.iter_mut().take(width.saturating_sub(1)) {
            *cont = Cell::CONTINUATION;
            if let Some(s) = style {
                cont.style = s;
            }
            written += 1;
        }
        written
    }

    #[inline]
    fn graphemes(&self) -> Cells<'_> {
        Cells {
            cells: self,
            front: 0,
            back: self.len(),
        }
    }

    // Both edges walk the raw slice: an index here is a column, and
    // `graphemes()` counts graphemes.
    #[inline]
    fn right_edge(&self) -> Option<usize> {
        <[Cell]>::iter(self).rposition(|cell| !cell.is_empty())
    }

    #[inline]
    fn left_edge(&self) -> Option<usize> {
        <[Cell]>::iter(self).position(|cell| !cell.is_empty())
    }
}

/// A row's cells in column order, one item per grapheme.
///
/// Continuation cells are skipped: they are the trailing columns of a wide
/// grapheme and are covered by the base cell that precedes them, so a consumer
/// sees each character exactly once.
///
/// The two ends have **separate cursors**. Sharing one — as this used to — made
/// `next_back` read `cells[front - 1]`, i.e. the *first* cell of the slice on a
/// fresh iterator, and then subtract the cell's width from `front`, underflowing
/// straight through zero. `right_edge` is `rposition`, so every erase-to-end
/// decision went through that path.
#[derive(Clone, Debug)]
pub struct Cells<'a> {
    cells: &'a [Cell],
    /// Next index to examine from the left.
    front: usize,
    /// One past the last index to examine from the right.
    back: usize,
}

impl<'a> Iterator for Cells<'a> {
    type Item = &'a Cell;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        while self.front < self.back {
            let cell = &self.cells[self.front];
            if cell.is_continuation() {
                self.front += 1;
                continue;
            }
            // Never past `back`: the two cursors must meet, not cross.
            self.front = (self.front + cell.column_width()).min(self.back);
            return Some(cell);
        }
        None
    }

    /// Bounds, never a count.
    ///
    /// The upper bound is one item per remaining column; the lower bound is
    /// zero, because a slice that begins inside a wide grapheme is all
    /// continuations and yields nothing at all. That gap is also why there is no
    /// [`ExactSizeIterator`] impl — there was one, contradicting this very
    /// method, and `rposition` trusts `len()` enough to assert on it.
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.back.saturating_sub(self.front)))
    }
}

impl FusedIterator for Cells<'_> {}

impl DoubleEndedIterator for Cells<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        while self.front < self.back {
            let mut at = self.back - 1;
            // Walk back over the trailing columns to the base cell they belong
            // to, stopping at `front` so the cursors cannot cross.
            while at > self.front && self.cells[at].is_continuation() {
                at -= 1;
            }

            self.back = at;
            let cell = &self.cells[at];
            if cell.is_continuation() {
                // Only reachable when the whole remaining span is
                // continuations — a slice cut through a wide grapheme.
                continue;
            }
            return Some(cell);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContext, Encoded};
    use ansi::{Color, Styled};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    fn row<const N: usize>() -> [Cell; N] {
        [Cell::EMPTY; N]
    }

    #[test]
    fn text_writes_one_cell_per_cluster() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("abc", None), 3);
        assert_eq!(cells[0], Cell::new('a'));
        assert_eq!(cells[2], Cell::new('c'));
        assert_eq!(cells[3], Cell::EMPTY, "nothing beyond the text is touched");
    }

    #[test]
    fn a_wide_grapheme_takes_a_continuation_cell() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("中a", None), 3);
        assert_eq!(cells[0], Cell::new('中'));
        assert_eq!(cells[1], Cell::CONTINUATION);
        assert_eq!(cells[2], Cell::new('a'));
    }

    /// The row used to end at the first cluster needing an arena: `write`
    /// resolved handles with no context, so one family emoji silently lost
    /// everything after it. Now the context rides in with the sources.
    #[test]
    fn an_extended_cluster_neither_stops_the_row_nor_needs_a_parameter() {
        let mut arena = Arena::new();
        let mut cells = row::<8>();

        let text = format!("a{FAMILY}b");
        let written = cells.write(Encoded::extended(&text, &mut arena), None);

        assert_eq!(written, 4, "1 + 2 + 1 columns");
        assert_eq!(arena.get(cells[1].grapheme()).unwrap(), FAMILY);
        assert_eq!(cells[2], Cell::CONTINUATION);
        assert_eq!(cells[3], Cell::new('b'), "the tail survives the cluster");
    }

    /// Without a context the cluster is *replaced*, not dropped: one cell in,
    /// one cell out, so the text after it keeps its place in the row. (The
    /// replacement is one column wide where the family was two, so this holds
    /// the cell order, not the exact column of everything downstream.)
    #[test]
    fn without_a_context_a_cluster_becomes_the_replacement() {
        let mut cells = row::<8>();
        let text = format!("a{FAMILY}b");

        assert_eq!(cells.write(&text, None), 3);
        assert_eq!(cells[0], Cell::new('a'));
        assert_eq!(cells[1], Cell::new(Grapheme::REPLACEMENT));
        assert_eq!(
            cells[2],
            Cell::new('b'),
            "the tail is neither lost nor shifted away"
        );
    }

    #[test]
    fn controls_never_occupy_a_cell() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("a\x1b\nb", None), 2);
        assert_eq!(cells[1], Cell::new('b'));
    }

    #[test]
    fn writing_stops_at_the_end_of_the_row() {
        let mut cells = row::<3>();
        assert_eq!(cells.write("abcdef", None), 3);
        assert_eq!(cells[2], Cell::new('c'));
    }

    /// Any source shape, not just text — the point of taking `IntoSources`.
    #[test]
    fn every_source_shape_writes() {
        let mut cells = row::<8>();
        assert_eq!(cells.write(['a', 'b'], None), 2);
        assert_eq!(cells.write(Grapheme::SPACE, None), 1);
        assert_eq!(cells.write(vec![String::from("x")], None), 1);
        assert_eq!(cells.write("cd".chars().rev(), None), 2);
        assert_eq!(cells[0], Cell::new('d'), "the last write starts at 0");
    }

    #[test]
    fn a_style_applies_to_continuations_too() {
        let mut cells = row::<4>();
        let style = Style::None.background(Color::Red);
        cells.write("中", Some(style));

        assert_eq!(cells[0].style, style);
        assert_eq!(cells[1].style, style, "a half-styled wide cell would tear");
    }

    /// Both ends of the iterator, over a row with a wide grapheme in it.
    #[test]
    fn cells_walk_from_either_end() {
        let mut cells = row::<6>();
        cells.write("a中b", None);

        let forward: Vec<_> = cells
            .graphemes()
            .map(|c| c.as_cluster_or(" ").to_string())
            .collect();
        assert_eq!(
            forward,
            ["a", "中", "b", " ", " "],
            "continuations are skipped"
        );

        let backward: Vec<_> = cells
            .graphemes()
            .rev()
            .map(|c| c.as_cluster_or(" ").to_string())
            .collect();
        assert_eq!(backward, [" ", " ", "b", "中", "a"]);
    }

    #[test]
    fn edges_find_the_cells_that_must_be_drawn() {
        let mut cells = row::<6>();
        assert_eq!(cells.right_edge(), None, "a blank row draws nothing");

        cells[2..].write("ab", None);
        assert_eq!(cells.left_edge(), Some(2));
        assert_eq!(cells.right_edge(), Some(3));
    }
}
