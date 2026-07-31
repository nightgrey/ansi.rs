use std::io::Write;
use ansi::{Capabilities, CursorPosition, DeleteCharacter, EraseCharacter, EraseDisplayToEnd, EraseLineToEnd, EraseLineToStart, InsertCharacter, Repeat, ScrollDown, ScrollUp, SelectGraphicRendition, Write as _, DECSTBM};
use geometry::{Bounded, Point};
use maybe::Maybe;
use crate::{Command, Graphemes};
use crate::next::{Anchor,Result, CursorState, Diff, Geometry, RendererCommand};

pub struct Encoder<W: Write> {
    pub out: W,
    pub capabilities: Capabilities,
    pub cursor: CursorState,
    pub anchor: Anchor,
}

impl<W: Write> Encoder<W> {
    pub fn new(out: W) -> Self {
        Self { out, capabilities: Capabilities::default(), cursor: CursorState::default(), anchor: Anchor::default() }
    }

    pub fn encode(&mut self, commands: &[RendererCommand], geometry: &Geometry, arena: &Graphemes) -> Result<()> {
        for command in commands.iter() {
            match *command {
                RendererCommand::Move(to) => {
                    if self.cursor.point == Some(to) {
                        continue;
                    }

                    self.out.write_escape(CursorPosition(to.y, to.x))?;
                    self.cursor.point = Some(to);
                }
                RendererCommand::Style(style) => {
                    if self.cursor.style != style {
                        self.out.write_escape(SelectGraphicRendition::Diff(self.cursor.style, style))?;
                        self.cursor.style = style;
                    }
                }
                RendererCommand::Grapheme { grapheme, width } => {
                    self.out.write_all(grapheme.as_str(arena).as_bytes())?;
                    if let Some(c) = self.cursor.as_mut() {
                        // `x == width` marks the delayed-wrap state; the next
                        // `Move` CRs out of it. Spans never print past their
                        // row, so nothing else runs while parked there.
                        c.x = c.x.saturating_add(width as u16).min(geometry.width());
                    }
                }
            }
        }

        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        if self.cursor.style.is_some() {
            self.out.write_escape(SelectGraphicRendition::Reset)?;
        }
        self.out.write_all(b"\r\n")?;
        self.cursor.clear();
        Ok(())
    }
}