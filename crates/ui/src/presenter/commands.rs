use super::{Coalesce, DirtySpans, RangedCursor, Span};
use crate::{Buffer, Cell, Grapheme};
use ansi::styled::Styled;
use ansi::{Attribute, Color, Style};
use std::fmt;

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
            Self::Scroll(ScrollCommand { top, bottom, by }) => {
                write!(f, "Scroll({top}..={bottom} by {by})")
            }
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
}

impl<'a, I: Iterator<Item = Span>> Commands<'a, I> {
    pub fn new(buf: &'a Buffer, spans: I) -> Self {
        Self {
            buf,
            spans,
            cursor: RangedCursor::default(),
        }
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
            return match self.cursor.span {
                None => {
                    let span = self.spans.next()?;
                    self.cursor.span = Some(span);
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
