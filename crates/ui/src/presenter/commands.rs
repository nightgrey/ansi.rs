use super::{Coalesce, DirtySpans, RangedCursor, Span};
use crate::{Buffer, Cell, Grapheme};
use ansi::styled::Styled;
use ansi::{Attribute, Color, Style};
use maybe::Maybe;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Move {
        x: u16,
        y: u16,
    },
    Style(Style),
    /// One grapheme cluster. `width` = cells it occupies (head +
    /// continuations) — handed over so the encoder's cursor tracking is
    /// guaranteed consistent with the buffer's width accounting.
    Grapheme {
        grapheme: Grapheme,
        width: u16,
    },
    /// Erase the next `n` cells rightward from the cursor. Producer
    /// guarantees: the `n` cells in `next` are the same attribute-free,
    /// foreground-free blank, the preceding [`Command::Style`] carried its
    /// style — so ECH (BCE: fills with the pen background) and printing `n`
    /// spaces realize the same cells — and **this always ends its span**:
    /// EL/ECH leave the cursor in place, and mid-span positioning relies on
    /// print-through, so an interior blank run must go through
    /// [`Command::Repeat`] instead (spaces print, and printing moves). With
    /// `to_eol` (see [`erase_from`]), *every* cell from the cursor to the
    /// end of the row is that blank, so EL-to-end-of-line qualifies too.
    /// The encoder picks whichever is cheapest.
    EraseCharacter {
        n: u16,
        to_eol: bool,
    },
    /// A run of `n` identical cells (same grapheme, same style, each
    /// `width` columns). The encoder picks REP or plain repetition.
    Repeat {
        grapheme: Grapheme,
        width: u16,
        n: u16,
    },
    /// Erase from the cursor to the end of the screen (ED). Emitted by the
    /// presenter's `clear_bottom` pre-pass with the cursor at column 0 of
    /// the first row of an all-default-blank bottom region of `next` (the
    /// presenter rewrites `prev` to match, like a scroll). Same BCE
    /// invariant as `Scroll` — the encoder resets the background first.
    EraseDisplayToEnd,
    /// Erase from the start of the line through the cursor (EL 1, cursor
    /// stays). Emitted by the presenter's `clear_leading` pre-pass with the
    /// cursor on the last cell of a leading all-`Cell::EMPTY` run in `next`
    /// (the presenter rewrites `prev` to match). Same BCE invariant as
    /// `Scroll` — the encoder resets the background first. Core ECMA-48,
    /// never capability-gated.
    EraseLineToStart,
    /// Insert `n` blank cells at the cursor (ICH, cursor stays); the rest
    /// of the line shifts right, cells pushed past the margin are lost.
    /// Emitted by the presenter's shift pre-pass, which guarantees the
    /// pushed-off cells are blanks and gates on `Capabilities::ICH` —
    /// imperative by the time it reaches the encoder (`prev` was already
    /// rewritten), no fallback. BCE: the encoder resets the background.
    InsertCharacter(u16),
    /// Delete `n` cells at the cursor (DCH, cursor stays); the rest of the
    /// line shifts left, blanks fill in from the right margin. Same
    /// pre-pass contract as [`Command::InsertCharacter`], gated on
    /// `Capabilities::DCH`. BCE: the encoder resets the background so the
    /// filled-in blanks are default (Go's `updatePen(blank)`).
    DeleteCharacter(u16),
    Scroll(ScrollCommand),
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Move { x, y } => write!(f, "MoveTo({x}, {y})"),
            Self::Style(style) => {
                write!(f, "Style(")?;
                let mut sep = "";
                if style.attributes != Attribute::None {
                    write!(f, "{}", style.attributes)?;
                    sep = ", ";
                }
                if style.foreground != Color::None {
                    write!(f, "{sep}{}", style.foreground)?;
                    sep = ", ";
                }
                if style.background != Color::None {
                    write!(f, "{sep}on {}", style.background)?;
                }
                write!(f, ")")
            }
            Self::Grapheme { grapheme, width } => {
                match grapheme.try_as_inline_str() {
                    Some(s) => write!(f, "{s:?}")?,
                    // Arena-backed clusters can't be resolved without the
                    // arena — show the raw handle.
                    None => write!(f, "{grapheme:?}")?,
                }
                if *width > 1 {
                    write!(f, " (w{width})")?;
                }
                Ok(())
            }
            Self::EraseCharacter { n, to_eol } => {
                write!(f, "Erase({n}{})", if *to_eol { ", to eol" } else { "" })
            }
            Self::Repeat { grapheme, width, n } => {
                match grapheme.try_as_inline_str() {
                    Some(s) => write!(f, "{s:?}")?,
                    None => write!(f, "{grapheme:?}")?,
                }
                write!(f, " ×{n}")?;
                if *width > 1 {
                    write!(f, " (w{width})")?;
                }
                Ok(())
            }
            Self::EraseDisplayToEnd => write!(f, "EraseBelow"),
            Self::EraseLineToStart => write!(f, "EraseToStart"),
            Self::InsertCharacter(n) => write!(f, "InsertBlanks({n})"),
            Self::DeleteCharacter(n) => write!(f, "DeleteCells({n})"),
            Self::Scroll(ScrollCommand { top, bottom, by }) => {
                write!(f, "Scroll({top}..={bottom} by {by})")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollCommand {
    pub top: u16,
    pub bottom: u16, // inclusive region [top, bot]
    pub by: i16,     // >0: content moved up (SU), <0: down (SD)
}

impl ScrollCommand {
    /// Model the terminal: apply the same scroll to `prev`, so the
    /// subsequent ordinary diff produces the residue for free. Rows are
    /// contiguous in `content`, so the rotation is one slice op.
    pub fn transform(&self, buffer: &mut Buffer) {
        let w = buffer.width as usize;
        let (top, bottom) = (self.top as usize, self.bottom as usize);
        let region = &mut buffer[top * w..(bottom + 1) * w];
        let k = self.by.unsigned_abs() as usize * w;
        if self.by > 0 {
            region.rotate_left(k);
            let n = region.len();
            region[n - k..].fill(Cell::default());
        } else {
            region.rotate_right(k);
            region[..k].fill(Cell::default());
        }
    }
}

pub struct Commands<'a, I> {
    buf: &'a Buffer, // the `next` buffer — the truth to paint
    spans: I,
    /// Dedup across the whole stream. NB: this makes the Style count in
    /// the output depend on span ordering — harmless while commands are
    /// encoded immediately; delete the field if you ever reorder/buffer
    /// them (the encoder dedups anyway).
    cursor: RangedCursor,
    /// Column where the current span's erasable blank suffix begins
    /// (see [`erase_from`]); recomputed when a span is pulled.
    erase_from: Option<u16>,
}

impl<'a, I: Iterator<Item = Span>> Commands<'a, I> {
    pub fn new(buf: &'a Buffer, spans: I) -> Self {
        Self {
            buf,
            spans,
            cursor: RangedCursor::default(),
            erase_from: None,
        }
    }
}

/// An EL-realizable blank: renders as a space and carries nothing EL
/// wouldn't reproduce — no attributes (underline/inverse/… paint on
/// blanks) and no foreground (invisible, but the screen model compares
/// cells exactly). The background is free: EL fills with the pen's.
fn erase_blank(cell: &Cell) -> bool {
    cell.is_blank() && cell.style().attributes.is_none() && cell.style().foreground.is_none()
}

/// The column where `span`'s erasable suffix starts, if EL could realize
/// it: the suffix and *everything beyond the span to the end of the row*
/// must be one uniform [`erase_blank`] — EL erases to end-of-line, so a
/// single differing tail cell (styled blank, text, wide pair) disqualifies.
fn erase_from(row: &[Cell], span: &Span) -> Option<u16> {
    let end = span.x.end as usize;
    let blank = *row.last()?;
    if !erase_blank(&blank) || row[end..].iter().any(|c| *c != blank) {
        return None;
    }
    let mut from = end;
    while from > span.x.start as usize && row[from - 1] == blank {
        from -= 1;
    }
    (from < end).then_some(from as u16)
}

impl<'a> Commands<'a, Coalesce<DirtySpans<'a>>> {
    #[must_use]
    pub fn from_coalesced_spans(prev: &'a Buffer, next: &'a Buffer) -> Self {
        Self::new(next, Coalesce::new(DirtySpans::new(prev, next)))
    }

    #[must_use]
    pub fn with_max_gap(mut self, max_gap: u16) -> Self {
        self.spans = self.spans.with_max_gap(max_gap);
        self
    }
}

impl<'a, I: Iterator<Item = Span>> Iterator for Commands<'a, I> {
    type Item = Command;

    fn next(&mut self) -> Option<Command> {
        loop {
            return match self.cursor.span {
                None => {
                    let span = self.spans.next()?;
                    self.cursor.span = Some(span);
                    self.erase_from = erase_from(self.buf.get_row(span.y), &span);
                    // Emitted unconditionally; the *encoder* elides it when
                    // its tracked cursor already matches. Cost knowledge
                    // stays in one place.
                    return Some(Command::Move {
                        y: span.y,
                        x: span.x.start,
                    });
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
                    // The first style of the stream is always emitted (the
                    // tracker starts unknown); the encoder elides it when its
                    // pen already matches.
                    let style = cell.style();
                    if self.cursor.style != Some(style) {
                        self.cursor.style = Some(style);
                        return Some(Command::Style(style));
                    }

                    // The rest of the span (and row) is one uniform blank —
                    // hand it over whole; the encoder picks EL vs. spaces.
                    if self.erase_from == Some(span.x.start) {
                        let n = span.x.end - span.x.start;
                        span.x.start = span.x.end;
                        return Some(Command::EraseCharacter { n, to_eol: true });
                    }

                    // A run of identical cells? Wide heads never run (their
                    // continuation breaks the equality), so runs are always
                    // single-width. A blank run that *ends* the span erases
                    // (EL/ECH leave the cursor put — fine, a Move follows);
                    // anything mid-span must keep the print-through cursor
                    // honest, so it repeats (spaces included). Cost stays in
                    // the encoder — it expands small runs into plain prints.
                    let at = span.x.start as usize;
                    let mut n = 1;
                    while at + n < span.x.end as usize && row[at + n] == *cell {
                        n += 1;
                    }
                    if n > 1 {
                        let ends_span = at + n == span.x.end as usize;
                        span.x.start += n as u16;
                        return Some(if erase_blank(cell) && ends_span {
                            Command::EraseCharacter {
                                n: n as u16,
                                to_eol: false,
                            }
                        } else {
                            Command::Repeat {
                                grapheme: cell.grapheme(),
                                width: 1,
                                n: n as u16,
                            }
                        });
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
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ansi::{Attribute, Color};

    #[test]
    fn command_display_is_compact() {
        assert_eq!(Command::Move { x: 4, y: 0 }.to_string(), "MoveTo(4, 0)");
        assert_eq!(
            Command::Grapheme {
                grapheme: Grapheme::new("X"),
                width: 1
            }
            .to_string(),
            "\"X\""
        );
        assert_eq!(
            Command::Grapheme {
                grapheme: Grapheme::new("世"),
                width: 2
            }
            .to_string(),
            "\"世\" (w2)"
        );
        assert_eq!(
            Command::Scroll(ScrollCommand {
                top: 0,
                bottom: 7,
                by: 2
            })
            .to_string(),
            "Scroll(0..=7 by 2)"
        );
        let style = Style {
            attributes: Attribute::Bold,
            foreground: Color::Red,
            background: Color::None,
        };
        assert_eq!(Command::Style(style).to_string(), "Style(Bold, Red)");
    }
}
