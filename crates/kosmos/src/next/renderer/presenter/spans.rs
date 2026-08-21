use crate::rendering::pen::Span;
use crate::{Buffer, Cell};
use std::ops::Range;

/// Find the first and last difference in a line
///
/// Optimized with early exit and chunk-based comparison for better performance.
pub fn find_span(prev: &[Cell], next: &[Cell]) -> Option<Range<usize>> {
    let len = prev.len();

    if len != next.len() {
        // Different lengths - entire line is different
        return Some(0..next.len().saturating_sub(1));
    }

    if len == 0 {
        return None;
    }

    // Fast path: check if lines are identical using memory comparison
    // This is much faster than cell-by-cell comparison for identical lines
    if prev == next {
        return None;
    }

    // Find first difference - scan forward
    let mut first_diff = 0;
    while first_diff < len && prev[first_diff] == next[first_diff] {
        first_diff += 1;
    }

    // If we reached the end, lines are identical (shouldn't happen due to fast path)
    if first_diff == len {
        return None;
    }

    // Find last difference - scan backward from end
    let mut last_diff = len - 1;
    while last_diff > first_diff && prev[last_diff] == next[last_diff] {
        last_diff -= 1;
    }

    Some(first_diff..last_diff)
}

#[derive(Debug, Clone, Copy)]
pub struct Spans<'a> {
    front: &'a Buffer,
    back: &'a Buffer,
    y: u16,
    x: u16,
}

impl<'a> Spans<'a> {
    #[must_use]
    pub fn new(front: &'a Buffer, back: &'a Buffer) -> Self {
        debug_assert_eq!((front.width, front.height), (back.width, back.height));
        Self {
            front,
            back,
            y: 0,
            x: 0,
        }
    }

    pub fn coalescing(self) -> Coalescing<Self> {
        Coalescing {
            inner: self,
            gap: DEFAULT_GAP,
            pending: None,
        }
    }
}

impl Iterator for Spans<'_> {
    type Item = Span;

    fn next(&mut self) -> Option<Span> {
        while self.y < self.back.height {
            let (prev, next) = (self.front.row(self.y), self.back.row(self.y));

            // Skip clean cells. The two scans below are one character apart
            // and mean opposite things — this one runs *to* the dirty run,
            // the next one runs *through* it. Giving both `!=` makes the
            // second exit immediately, so every span is empty, `self.x` never
            // advances, and the iterator spins forever.
            while self.x < next.len() as u16 && prev[self.x as usize] == next[self.x as usize] {
                self.x += 1;
            }

            if self.x >= next.len() as u16 {
                self.y += 1;
                self.x = 0;
                continue;
            }

            // Consume the dirty run.
            let mut start = self.x;

            while self.x < next.len() as u16 && prev[self.x as usize] != next[self.x as usize] {
                self.x += 1;
            }

            let mut end = self.x;

            // Snap to cluster boundaries
            {
                // A span boundary never splits a head/continuation
                // pair in *either* buffer. (Prev matters too: overprinting only half
                // of a wide glyph that used to be there leaves the terminal free to
                // render garbage in the other half.)

                // Starting on anyone's continuation cell? Back up to its head.
                // (Loops, not ifs: cheap, and future-proof for width > 2 clusters.)
                while start > 0
                    && (prev[start as usize].is_continuation()
                        || next[start as usize].is_continuation())
                {
                    start -= 1;
                }

                // Cell *at* the end boundary is a continuation? The pair straddles
                // the boundary — extend to swallow it.
                while ((end) as usize) < next.len()
                    && (prev[end as usize].is_continuation()
                        || next[end as usize].is_continuation())
                {
                    end += 1;
                }
            }

            let span = Span::new(start..end, self.y);

            // Snapping may extend past the scan cursor; keep it monotone
            // so spans never overlap
            self.x = self.x.max(span.x.end);
            return Some(span);
        }
        None
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NonEmptySpans<'a> {
    buffer: &'a Buffer,
    y: u16,
    x: u16,
}

impl<'a> NonEmptySpans<'a> {
    #[must_use]
    pub fn new(buffer: &'a Buffer) -> Self {
        Self { buffer, y: 0, x: 0 }
    }

    pub fn coalescing(self) -> Coalescing<Self> {
        Coalescing {
            inner: self,
            gap: DEFAULT_GAP,
            pending: None,
        }
    }
}

impl Iterator for NonEmptySpans<'_> {
    type Item = Span;

    fn next(&mut self) -> Option<Span> {
        while self.y < self.buffer.height {
            let row = self.buffer.row(self.y);

            // Skip empty cells
            while self.x < row.len() as u16 && row[self.x as usize].is_empty() {
                self.x += 1;
            }

            if self.x >= row.len() as u16 {
                self.y += 1;
                self.x = 0;
                continue;
            }

            // Consume the non-empty run
            let mut start = self.x;

            while self.x < row.len() as u16 && !row[self.x as usize].is_empty() {
                self.x += 1;
            }

            let mut end = self.x;

            // Snap to cluster boundaries
            {
                // Starting on a continuation cell? Back up to its head.
                while start > 0 && row[start as usize].is_continuation() {
                    start -= 1;
                }

                // Cell at the end boundary is a continuation? Extend to swallow it.
                while (end as usize) < row.len() && row[end as usize].is_continuation() {
                    end += 1;
                }
            }

            let span = Span::new(start..end, self.y);

            // Snapping may extend past the scan cursor; keep it monotone
            self.x = self.x.max(span.x.end);
            return Some(span);
        }
        None
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Stage 2: Coalesce — merge spans separated by small gaps
// ═══════════════════════════════════════════════════════════════════════

const DEFAULT_GAP: u16 = 4;

/// Merging is always *correct* (gap cells are unchanged; reprinting them
/// from `next` is a visual no-op) — `max_gap` is purely the cost model:
/// below ~4 cells, overprinting beats a cursor-motion escape.
///
/// Relies on the input being sorted by (row, col) and non-overlapping,
/// which `DirtySpans` guarantees by construction.
#[derive(Debug, Clone, Copy)]
pub struct Coalescing<I: Iterator<Item = Span>> {
    inner: I,
    gap: u16,
    pending: Option<Span>,
}
impl<I: Iterator<Item = Span>> Coalescing<I> {
    pub fn from_iter(inner: I) -> Self {
        Self {
            inner,
            gap: DEFAULT_GAP,
            pending: None,
        }
    }
}
impl<'a> Coalescing<Spans<'a>> {
    pub fn new(front: &'a Buffer, back: &'a Buffer) -> Self {
        Self {
            inner: Spans::new(front, back),
            gap: DEFAULT_GAP,
            pending: None,
        }
    }
}

impl<I: Iterator<Item = Span>> Coalescing<I> {
    pub fn with_gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }
}

impl<I: Iterator<Item = Span>> Iterator for Coalescing<I> {
    type Item = Span;

    fn next(&mut self) -> Option<Span> {
        let mut current = self.pending.take().or_else(|| self.inner.next())?;
        for span in self.inner.by_ref() {
            let mergeable =
                span.y == current.y && span.x.start.saturating_sub(current.x.end) <= self.gap;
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
