use std::io;
use std::io::{BufWriter, Write};
use ansi::{Mode, ResetMode, SetMode, Style, Styled, Write as _};
use geometry::Point;
use utils::CountingWriter;
use crate::{Buffer, Cell, Coalesce, Command, Commands, Damage, DirtySpans, Grapheme, Graphemes, ScrollDetection, Span};
use super::{CursorState, Encoder, Diff, Geometry, Screen, Tracked, Anchor};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererCommand {
    Move(Point),
    Style(Style),
    Grapheme {
        grapheme: Grapheme,
        width: usize,
    },
    // EraseCharacter(u16),
    // EraseToEndOfLine,
    // Repeat {
    //     grapheme: Grapheme,
    //     width: u16,
    //     n: u16,
    // },
    //
    // EraseDisplayToEnd,
    // EraseLineToStart,
    // InsertCharacter(u16),
    // DeleteCharacter(u16),
    // Scroll {
    //     top: u16,
    //     bottom: u16,
    //     by: i16,
    // },
}

pub struct Presenter {
    pub cursor: Tracked<CursorState>,
    pub scratch: Vec<RendererCommand>,
}

impl Presenter {
    pub fn new() -> Self {
        Self {
            cursor: Tracked::default(),
            scratch: Vec::new(),
        }
    }
    /// Writes one complete frame: the diff that turns `prev` into `next`,
    /// bracketed by synchronized-output and flushed to the terminal.
    ///
    /// `prev` is the caller's model of the screen; a detected scroll is
    /// applied to it so the ordinary diff produces the residue. `next` is
    /// left untouched — the caller keeps both buffers and swaps them.
    pub fn present(
        &mut self,
        back: &mut Buffer,
        front: &Buffer,
    ) -> io::Result<&[RendererCommand]> {
        let mut current = Point::new(0, 0);

        while current.y < front.height() {
            if back.get_row(current.y) == front.get_row(current.y) {
                current.y += 1;
                continue;
            }

            let (prev, next) = (back.get_row(current.y), front.get_row(current.y));

            // skip equal cells
            while current.x < next.len() as u16 && prev[current.x as usize] == next[current.x as usize] {
                current.x += 1;
            }
            if current.x >= next.len() as u16 {
                current.y += 1;
                current.x = 0;
                continue;
            }
            let start = current.x;
            while current.x < next.len() as u16 && prev[current.x as usize] != next[current.x as usize] {
                current.x += 1;
            }

            let span = (start..current.x, current.y);
            let cell = &next[span.0.start as usize];
            self.scratch.push(RendererCommand::Move(Point::new(span.0.start, span.1)));
            self.scratch.push(RendererCommand::Style(cell.style()));
            self.scratch.push(RendererCommand::Grapheme {
                grapheme: cell.grapheme(),
                width: cell.display_width(),
            });
        }
        Ok(&self.scratch)
    }
}