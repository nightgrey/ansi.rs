
// ═══════════════════════════════════════════════════════════════════════
// Span
// ═══════════════════════════════════════════════════════════════════════

use std::ops::Range;
use crate::{Buffer, Cell};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub row: u16,
    pub cols: Range<u16>,
}

// ═══════════════════════════════════════════════════════════════════════
// Stage 1: DirtySpans — which cells changed?
// ═══════════════════════════════════════════════════════════════════════

pub struct DirtySpans<'a> {
    prev: &'a Buffer,
    next: &'a Buffer,
    row: u16,
    col: usize, // scan cursor within the current row
}

impl<'a> DirtySpans<'a> {
    pub fn new(prev: &'a Buffer, next: &'a Buffer) -> Self {
        debug_assert_eq!((prev.width, prev.height), (next.width, next.height));
        Self { prev, next, row: 0, col: 0 }
    }

    /// Invariant enforced: a span boundary never splits a head/continuation
    /// pair — in *either* buffer. (Prev matters too: overprinting only half
    /// of a wide glyph that used to be there leaves the terminal free to
    /// render garbage in the other half.)
    fn snap_to_clusters(
        prev: &[Cell],
        next: &[Cell],
        raw: Range<usize>,
        row: u16,
    ) -> Span {
        let mut start = raw.start;
        let mut end = raw.end;

        // Starting on anyone's continuation cell? Back up to its head.
        // (Loops, not ifs: cheap, and future-proof for width > 2 clusters.)
        while start > 0
            && (prev[start].is_continuation() || next[start].is_continuation())
        {
            start -= 1;
        }
        // Cell *at* the end boundary is a continuation? The pair straddles
        // the boundary — extend to swallow it.
        while end < next.len()
            && (prev[end].is_continuation() || next[end].is_continuation())
        {
            end += 1;
        }

        Span { row, cols: start as u16..end as u16 }
    }
}

impl<'a> Iterator for DirtySpans<'a> {
    type Item = Span;

    fn next(&mut self) -> Option<Span> {
        while self.row < self.next.height {
            let (prev, next) = (self.prev.get_row(self.row), self.next.get_row(self.row));

            // skip equal cells
            while self.col < next.len() && prev[self.col] == next[self.col] {
                self.col += 1;
            }
            if self.col >= next.len() {
                self.row += 1;
                self.col = 0;
                continue;
            }
            // consume the dirty run
            let start = self.col;
            while self.col < next.len() && prev[self.col] != next[self.col] {
                self.col += 1;
            }
            let span = DirtySpans::snap_to_clusters(prev, next, start..self.col, self.row);
            // snapping may extend past the scan cursor; keep it monotone
            // so spans never overlap
            self.col = self.col.max(span.cols.end as usize);
            return Some(span);
        }
        None
    }
}


// ═══════════════════════════════════════════════════════════════════════
// Stage 2: Coalesce — merge spans separated by small gaps
// ═══════════════════════════════════════════════════════════════════════

/// Merging is always *correct* (gap cells are unchanged; reprinting them
/// from `next` is a visual no-op) — `max_gap` is purely the cost model:
/// below ~4 cells, overprinting beats a cursor-motion escape.
///
/// Relies on the input being sorted by (row, col) and non-overlapping,
/// which DirtySpans guarantees by construction.
pub struct Coalesce<I: Iterator<Item = Span>> {
    inner: I,
    max_gap: u16,
    pending: Option<Span>,
}

impl<I: Iterator<Item = Span>> Coalesce<I> {
    pub fn new(inner: I, max_gap: u16) -> Self {
        Self { inner, max_gap, pending: None }
    }
}

impl<I: Iterator<Item = Span>> Iterator for Coalesce<I> {
    type Item = Span;

    fn next(&mut self) -> Option<Span> {
        let mut cur = self.pending.take().or_else(|| self.inner.next())?;
        for s in self.inner.by_ref() {
            let mergeable = s.row == cur.row
                && s.cols.start.saturating_sub(cur.cols.end) <= self.max_gap;
            if mergeable {
                cur.cols.end = cur.cols.end.max(s.cols.end);
            } else {
                self.pending = Some(s);
                break;
            }
        }
        Some(cur)
    }
}
