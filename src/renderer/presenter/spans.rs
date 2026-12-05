use crate::{Buffer, Span};

/// The dirty spans of two buffers: the minimal set of row ranges where
/// `front` and `back` differ, sorted by (row, column) and never overlapping.
///
/// A span boundary never splits a wide grapheme's head/continuation pair in
/// either buffer, so every span is printable on its own.
#[derive(Debug, Clone, Copy)]
pub struct Spans<'a> {
    /// What the terminal shows.
    front: &'a Buffer,
    /// The frame just composed.
    back: &'a Buffer,
    /// The row the scan is on.
    y: u16,
    /// The column the scan is at.
    x: u16,
}

impl<'a> Spans<'a> {
    /// Diff `front` against `back` and iterate their dirty spans.
    ///
    /// Both buffers must be the same size.
    #[must_use]
    pub fn new(front: &'a Buffer, back: &'a Buffer) -> Self {
        debug_assert_eq!(
            (front.width(), front.height()),
            (back.width(), back.height())
        );
        Self {
            front,
            back,
            y: 0,
            x: 0,
        }
    }

    /// Wrap this iterator so that spans separated by a small gap on the same
    /// row are merged into one wider span (see [`Coalescing`]).
    #[must_use]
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
        while self.y < self.back.height() {
            let (prev, next) = unsafe {
                (
                    self.front.row_unchecked(self.y),
                    self.back.row_unchecked(self.y),
                )
            };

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

// ═══════════════════════════════════════════════════════════════════════
// Stage 2: Coalesce — merge spans separated by small gaps
// ═══════════════════════════════════════════════════════════════════════

const DEFAULT_GAP: u16 = 4;

/// An iterator that merges dirty spans separated by a small gap on the same
/// row into one wider span.
///
/// Merging is always *correct* (gap cells are unchanged; reprinting them
/// from `back` is a visual no-op) — the gap is purely the cost model:
/// below ~4 cells, overprinting beats a cursor-motion escape.
///
/// Relies on the input being sorted by (row, column) and non-overlapping,
/// which [`Spans`] guarantees by construction.
#[derive(Debug, Clone, Copy)]
pub struct Coalescing<I: Iterator<Item = Span>> {
    inner: I,
    gap: u16,
    pending: Option<Span>,
}

impl<I: Iterator<Item = Span>> Coalescing<I> {
    /// Coalesce any iterator of spans, with the default gap.
    #[must_use]
    pub fn from_iter(inner: I) -> Self {
        Self {
            inner,
            gap: DEFAULT_GAP,
            pending: None,
        }
    }

    /// Set the maximum gap (in cells) that a span will bridge to merge with
    /// the next span on the same row.
    #[must_use]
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
