use ansi::Style;
use crate::{Buffer, Cell, Grapheme};
use super::{RangedCursor, Coalesce, DirtySpans, Span};
// TODO(cost-model): style-aware variant — a gap whose cells' style differs
// from the surrounding run forces SGR churn that can cost more than the
// saved CUF. Composable form: `coalesce_by(spans, mergeable: impl Fn(&Span,
// &Span) -> bool)` with a closure capturing &next. Measure first.

// ═══════════════════════════════════════════════════════════════════════
// Stage 3: Commands — spans → abstract terminal commands
// ═══════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    MoveTo { x: u16, y: u16 },
    Style(Style),
    /// One grapheme cluster. `width` = cells it occupies (head +
    /// continuations) — handed over so the encoder's cursor tracking is
    /// guaranteed consistent with the buffer's width accounting.
    Grapheme { grapheme: Grapheme, width: u16 },
    Scroll { top: u16, bottom: u16, by: i16 },
}

pub struct Commands<'a, I> {
    buf: &'a Buffer, // the `next` buffer — the truth to paint
    spans: I,
    /// Dedup across the whole stream. NB: this makes the Style count in
    /// the output depend on span ordering — harmless while commands are
    /// encoded immediately; delete the field if you ever reorder/buffer
    /// them (the encoder dedups anyway).
    cursor: RangedCursor,
}

impl<'a, I: Iterator<Item = Span>> Commands<'a, I> {
    pub fn new(buf: &'a Buffer, spans: I) -> Self {
        Self { buf, spans, cursor: RangedCursor::default() }
    }
}

impl<'a> Commands<'a, Coalesce<DirtySpans<'a>>> {
    pub fn from_coalesced_spans(prev: &'a Buffer, next: &'a Buffer) -> Self {
        Self::new(next, Coalesce::new(DirtySpans::new(prev, next)))
    }
    
    pub fn with_max_gap(mut self, max_gap: u16) -> Self {
        self.spans = self.spans.with_max_gap(max_gap);
        self
    }
}

impl<'a, I: Iterator<Item = Span>> Iterator for Commands<'a, I> {
    type Item = Command;

    fn next(&mut self) -> Option<Command> {
        loop {
            return match self.cursor.span() {
                None => {
                    let span = self.spans.next()?;
                    self.cursor.span = Some(span);
                    // Emitted unconditionally; the *encoder* elides it when
                    // its tracked cursor already matches. Cost knowledge
                    // stays in one place.
                    Some(Command::MoveTo { y: span.y, x: span.x.start })
                }
                Some(ref mut span) => {
                    if span.x.start >= span.x.end {
                        self.cursor.forget();
                        continue;
                    }

                    let buf: &'a Buffer = self.buf;
                    let row: &'a [Cell] = buf.get_row(span.y);
                    let cell: &'a Cell = &row[span.x.start as usize];
                    // Snapping guarantees spans never start mid-cluster; tripwire
                    // for stage-1 invariant violations:
                    debug_assert!(!cell.is_continuation());

                    // Style change? Emit it *without* advancing — the text for
                    // this cell comes on the following pull. This two-step keeps
                    // the machine at one command per next() with no queue.
                    if self.cursor.style != cell.style {
                        self.cursor.style = cell.style;
                        return Some(Command::Style(cell.style));
                    }

                    // Consume head + its continuation cells.
                    let start = span.x.start;
                    span.x.start += 1;
                    while (span.x.start as usize) < row.len()
                        && row[span.x.start as usize].is_continuation()
                    {
                        span.x.start += 1;
                    }
                    Some(Command::Grapheme {
                        grapheme: cell.grapheme(),
                        width: span.x.start - start,
                    })
                }
            }
        }
    }
}
