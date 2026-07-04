use ansi::Style;
use crate::{Buffer, Cell, Grapheme};
use crate::present::{ScrollOp, Span};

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

impl From<ScrollOp> for Command {
    fn from(op: ScrollOp) -> Self {
        Command::Scroll { top: op.top, bottom: op.bottom, by: op.by }
    }
}

#[derive(Clone, Copy)]
struct Cursor {
    row: u16,
    col: u16,
    end: u16,
}

pub struct Commands<'a, I> {
    buf: &'a Buffer, // the `next` buffer — the truth to paint
    spans: I,
    cur: Option<Cursor>,
    /// Dedup across the whole stream. NB: this makes the Style count in
    /// the output depend on span ordering — harmless while commands are
    /// encoded immediately; delete the field if you ever reorder/buffer
    /// them (the encoder dedups anyway).
    last_style: Option<Style>,
}

impl<'a, I: Iterator<Item = Span>> Commands<'a, I> {
    pub fn new(buf: &'a Buffer, spans: I) -> Self {
        Self { buf, spans, cur: None, last_style: None }
    }
}

impl<'a, I: Iterator<Item = Span>> Iterator for Commands<'a, I> {
    type Item = Command;

    fn next(&mut self) -> Option<Command> {
        loop {
            if self.cur.is_none() {
                let s = self.spans.next()?;
                let c = Cursor { row: s.row, col: s.cols.start, end: s.cols.end };
                self.cur = Some(c);
                // Emitted unconditionally; the *encoder* elides it when
                // its tracked cursor already matches. Cost knowledge
                // stays in one place.
                return Some(Command::MoveTo { y: c.row, x: c.col });
            }
            let c = self.cur.as_mut().unwrap();
            if c.col >= c.end {
                self.cur = None;
                continue;
            }

            let buf: &'a Buffer = self.buf;
            let row: &'a [Cell] = buf.get_row(c.row);
            let cell: &'a Cell = &row[c.col as usize];
            // Snapping guarantees spans never start mid-cluster; tripwire
            // for stage-1 invariant violations:
            debug_assert!(!cell.is_continuation());

            // Style change? Emit it *without* advancing — the text for
            // this cell comes on the following pull. This two-step keeps
            // the machine at one command per next() with no queue.
            if self.last_style != Some(cell.style) {
                self.last_style = Some(cell.style);
                return Some(Command::Style(cell.style));
            }

            // Consume head + its continuation cells.
            let start = c.col;
            c.col += 1;
            while (c.col as usize) < row.len()
                && row[c.col as usize].is_continuation()
            {
                c.col += 1;
            }
            return Some(Command::Grapheme {
                grapheme: cell.grapheme(),
                width: c.col - start,
            });
        }
    }
}
