//! Row-writing helpers and cell iteration.
//!
//! [`Cells`] is a stateless namespace that provides the shared logic for
//! writing graphemes and strings into cell slices. It also houses the
//! canonical cell iterator ([`CellsIter`]) — the single source of truth
//! for walking a row's cells in column order, correctly skipping continuation
//! cells and advancing over cleared slots.
//!
//! # Wide-cell invariant
//!
//! A wide character (e.g. `'中'`, display width 2) occupies a *base cell*
//! followed by one or more *continuation cells*. [`CellsIter`] skips
//! continuations so consumers see each distinct character exactly once.
//! [`write_grapheme`](Cells::write_grapheme) enforces this invariant when
//! building rows.

use crate::{Cell, Grapheme, GraphemeContextMut, GraphemeError, Sources};
use ansi::Style;

/// A stateless namespace of row-level operations on cell slices.
///
/// All methods accept `&[Cell]` / `&mut [Cell]` and operate on a single
/// buffer row at a time. The caller is responsible for slicing out the
/// desired row before calling these helpers.
#[derive(Debug)]
pub struct Cells;

impl Cells {
    /// Iterates the base cells of a row slice in column order.
    ///
    /// This is the single source of truth for walking a row's cells: continuation
    /// cells (the trailing positions of a wide grapheme) are skipped because they
    /// are implicitly covered by their base cell, and each base cell advances the
    /// column cursor by [`Cell::advance`] so cleared cells still occupy a column.
    ///
    /// Each item is `(column, cell)` where `column` is the cell's starting column
    /// relative to the start of the slice.
    #[inline]
    #[must_use]
    pub fn run(cells: &[Cell]) -> CellsIter<'_> {
        CellsIter {
            cells,
            idx: 0,
            col: 0,
        }
    }

    /// Index of the last cell in `row` that must be drawn, or `None` if the row
    /// is entirely blank.
    ///
    /// This is the single source of truth for "where does a row's drawable
    /// content end" — used to trim trailing blanks before an erase-to-end.
    /// A cleared cell that carries a style (e.g. a background colour) is *not*
    /// blank and must still be painted, so the test is
    /// [`Cell::is_empty`] (glyph *and* style absent) **negated**: this wants the
    /// last cell that is *not* empty. Returning the last empty one instead — as
    /// it used to — names a blank as the content edge, which is the opposite
    /// answer everywhere it matters.
    #[inline]
    pub fn last(cells: &[Cell]) -> Option<usize> {
        cells.iter().rposition(|cell| !cell.is_empty())
    }

    /// Writes a string left-to-right, delegating each
    /// individual write (and the wide-cell invariant) to [`write_grapheme`].
    /// The cursor advances by each grapheme's measured width; zero-width
    /// graphemes still advance by 1 via `write_grapheme`'s own `span` floor.
    ///
    /// Stops as soon as `cells` is exhausted, so a string wider than the
    /// available space is clipped — the last grapheme that straddles the edge
    /// is written but its continuation cells are truncated by `write_grapheme`.
    /// Returns the total column span actually written (`<= cells.len()`).
    ///
    /// All graphemes share `style`; pass `None` to leave existing styles
    /// untouched, matching `write_grapheme`'s contract.
    ///
    /// `ctx` interns whatever cannot be inlined. Without one a multi-scalar
    /// cluster has nowhere to live — see [`write_inline`](Self::write_inline),
    /// and note that the arena-less version cannot render such a cluster at all.
    pub fn write(
        cells: &mut [Cell],
        sources: impl Sources,
        style: Option<Style>,
        ctx: &mut impl GraphemeContextMut,
    ) -> usize {
        Self::write_handles(cells, sources.interned(ctx), style)
    }

    /// [`write`](Self::write) with no context: a cluster that would need the
    /// arena is written as [`Grapheme::REPLACEMENT`].
    ///
    /// For the buffer constructors and other call sites that hold no arena.
    /// Prefer [`write`](Self::write) anywhere the text is user content.
    pub fn write_inline(cells: &mut [Cell], sources: impl Sources, style: Option<Style>) -> usize {
        Self::write_handles(cells, sources.inlined(), style)
    }

    /// The shared body of both writers.
    ///
    /// An `Err` substitutes [`Grapheme::REPLACEMENT`] rather than ending the
    /// row. Returning early — as this used to — truncated the whole line at the
    /// first cluster needing an arena, so a paragraph containing one family
    /// emoji lost everything after it.
    fn write_handles(
        mut cells: &mut [Cell],
        handles: impl Iterator<Item = Result<Grapheme, GraphemeError>>,
        style: Option<Style>,
    ) -> usize {
        let mut written = 0;

        for handle in handles {
            if cells.is_empty() {
                break;
            }

            let grapheme = handle.unwrap_or(Grapheme::REPLACEMENT);
            let n = Cells::write_grapheme(cells, grapheme, style);

            cells = &mut cells[n..];
            written += n;
        }

        written
    }

    /// Write a grapheme into the given cells.
    ///
    /// For details on the protocol, see [`Cells::write`].

    pub fn write_grapheme(cells: &mut [Cell], grapheme: Grapheme, style: Option<Style>) -> usize {
        let width = grapheme.column_width() as usize;

        let Some((cell, rest)) = cells.split_first_mut() else {
            return 0;
        };

        cell.set(grapheme);
        if let Some(style) = style {
            cell.style = style;
        }

        let mut written = 1;

        for continuation in rest.iter_mut().take(width - 1) {
            *continuation = Cell::CONTINUATION;
            if let Some(style) = style {
                continuation.style = style;
            }
            written += 1;
        }

        written
    }

    /// Write whole cells into the given cells.
    ///
    /// Each cell keeps **its own** style unless `style` overrides it — these are
    /// cells, not bare graphemes, so their styles are content. Passing the
    /// caller's `style` straight through (as this used to) dropped every one of
    /// them. For details on the rest of the protocol, see [`Cells::write`].
    pub fn write_cells(
        cells: &mut [Cell],
        value: impl IntoIterator<Item = Cell>,
        style: Option<Style>,
    ) -> usize {
        let mut written = 0;
        let mut rest = cells;

        for cell in value {
            if rest.is_empty() {
                break;
            }

            let n = Cells::write_grapheme(rest, cell.grapheme, Some(style.unwrap_or(cell.style)));

            rest = &mut rest[n..];
            written += n;
        }

        written
    }
}

/// Iterator over the cells of a row slice, in left-to-right column order.
#[derive(Clone, Debug)]
pub struct CellsIter<'a> {
    cells: &'a [Cell],
    idx: usize,
    col: u16,
}

impl<'a> CellsIter<'a> {
    /// Create a new cell iterator over a row slice.
    ///
    /// Starts at column 0 (relative to the slice), skipping continuation
    /// cells and advancing by each cell's display width.
    #[inline]
    #[must_use]
    pub fn new(cells: &'a [Cell]) -> Self {
        Self {
            cells,
            idx: 0,
            col: 0,
        }
    }
}

impl<'a> Iterator for CellsIter<'a> {
    type Item = (u16, &'a Cell);

    /// Yields the next base cell with its starting column.
    ///
    /// Continuation cells (the trailing positions of wide graphemes) are
    /// skipped — each distinct visible character is yielded exactly once.
    /// Each base cell advances the column cursor by
    /// [`Cell::advance`], so cleared cells still occupy a column.
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let cell = self.cells.get(self.idx)?;

            // Continuations are absorbed by their base cell. Empty (cleared)
            // cells are *not* continuations and must be yielded.
            if cell.is_continuation() {
                self.idx += 1;
                continue;
            }

            let col = self.col;
            let advance = cell.column_width();
            self.col += advance as u16;
            self.idx += advance;
            return Some((col, cell));
        }
    }

    /// Size hint for the remaining cells.
    ///
    /// Lower bound is `0` (the remaining slice could be entirely
    /// continuations). Upper bound is the number of remaining slots.
    fn size_hint(&self) -> (usize, Option<usize>) {
        // The remaining slice could be entirely continuations, so the lower
        // bound is 0; each base cell consumes at least one slot.
        (0, Some(self.cells.len().saturating_sub(self.idx)))
    }
}

impl std::iter::FusedIterator for CellsIter<'_> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContext};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    /// A cluster needing the arena must not end the row.
    ///
    /// `write` used to resolve handles without a context at all, so the first
    /// multi-scalar cluster returned `AllocationRequested` and the whole write
    /// returned early — a paragraph containing one family emoji silently lost
    /// every character after it.
    #[test]
    fn an_extended_cluster_does_not_truncate_the_row() {
        let mut arena = Arena::new();
        let mut cells = [Cell::EMPTY; 12];

        let written = Cells::write(&mut cells, "a👨\u{200D}👩\u{200D}👧b", None, &mut arena);

        // 1 + 2 (the family is wide) + 1.
        assert_eq!(written, 4);
        assert_eq!(cells[0], Cell::new('a'));
        assert!(cells[1].is_extended(), "the family must have interned");
        assert_eq!(arena.get(cells[1].grapheme()).unwrap(), FAMILY);
        assert_eq!(cells[2], Cell::CONTINUATION);
        assert_eq!(cells[3], Cell::new('b'), "the tail must survive");
        assert_eq!(arena.len(), 1);
    }

    /// Without a context the cluster has nowhere to live, so it becomes a
    /// replacement — which keeps the *columns* right, unlike dropping it.
    #[test]
    fn write_inline_substitutes_rather_than_truncating() {
        let mut cells = [Cell::EMPTY; 12];

        let written = Cells::write_inline(&mut cells, "ae\u{0301}b", None);

        assert_eq!(written, 3);
        assert_eq!(cells[0], Cell::new('a'));
        assert_eq!(cells[1], Cell::new('\u{FFFD}'));
        assert_eq!(cells[2], Cell::new('b'));
    }

    /// Controls never reach a cell.
    #[test]
    fn controls_are_dropped_on_the_way_in() {
        let mut arena = Arena::new();
        let mut cells = [Cell::EMPTY; 8];

        let written = Cells::write(&mut cells, "a\x1b\x07b", None, &mut arena);

        assert_eq!(written, 2);
        assert_eq!(cells[0], Cell::new('a'));
        assert_eq!(cells[1], Cell::new('b'));
    }

    /// `last` names the last cell that must be *drawn*, not the last blank one.
    #[test]
    fn last_finds_the_content_edge() {
        let mut arena = Arena::new();
        let mut cells = [Cell::EMPTY; 8];
        assert_eq!(Cells::last(&cells), None, "a blank row has no content");

        Cells::write(&mut cells, "abc", None, &mut arena);
        assert_eq!(Cells::last(&cells), Some(2));
    }
}
