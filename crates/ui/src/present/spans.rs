
// ═══════════════════════════════════════════════════════════════════════
// Span
// ═══════════════════════════════════════════════════════════════════════

use std::ops;
use crate::{Buffer, Cell};
use crate::present::cursor::Span;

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
        raw: ops::Range<usize>,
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

        Span::new(row, start as u16..end as u16)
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
            self.col = self.col.max(span.x.end as usize);
            return Some(span);
        }
        None
    }
}


// ═══════════════════════════════════════════════════════════════════════
// Stage 2: Coalesce — merge spans separated by small gaps
// ═══════════════════════════════════════════════════════════════════════

const DEFAULT_MAX_GAP: u16 = 4;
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
    pub fn new(inner: I) -> Self {
        Self { inner, max_gap: DEFAULT_MAX_GAP, pending: None }
    }

    pub fn with_max_gap(mut self, max_gap: u16) -> Self {
        self.max_gap = max_gap;
        self
    }
}

impl<I: Iterator<Item = Span>> Iterator for Coalesce<I> {
    type Item = Span;

    fn next(&mut self) -> Option<Span> {
        let mut current = self.pending.take().or_else(|| self.inner.next())?;
        for span in self.inner.by_ref() {
            let mergeable = span.y == current.y
                && span.x.start.saturating_sub(current.x.end) <= self.max_gap;
            if mergeable {
                current.x.end = current.x.end.max(span.x.end);
            } else {
                self.pending = Some(span);
                break;
            }
        }
        Some(current)
    }
}
