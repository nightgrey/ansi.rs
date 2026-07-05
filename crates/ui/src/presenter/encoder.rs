use crate::Graphemes;
use crate::presenter::cursor::Cursor;
use crate::presenter::{Command, ScrollOp};
use ansi::{
    Color, Control, CostModel, CursorBackward, CursorForward, CursorPosition, DECSTBM, ScrollDown,
    ScrollUp, SelectGraphicRendition, Style,
};
use geometry::Point;
use maybe::Maybe;
use std::io;

/// Turns [`Command`]s into the cheapest escape sequences that realize them,
/// tracking the terminal state (cursor position, SGR) needed to do so.
///
/// It models the terminal's screen, so it knows the screen's geometry:
/// `height` decides when `\r\n` would scroll, `width` when printing reaches
/// the delayed-wrap column.
pub struct Encoder {
    /// `None` = unknown (startup, resize, post-scroll, post-wrap) → next MoveTo is a
    /// full CUP. Four bytes buys us out of a compatibility swamp.
    cursor: Cursor,
    height: u16,
    width: u16,
}

impl Encoder {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            cursor: Cursor::default(),
            height,
            width,
        }
    }

    pub fn encode(
        &mut self,
        cmd: Command,
        arena: &Graphemes,
        w: &mut (impl io::Write + ansi::Write),
    ) -> io::Result<()> {
        match cmd {
            Command::MoveTo { x, y } => {
                // Cheapest *true* sentence that moves the cursor. Deliberately no
                // print-through here — that decision was already made upstream by
                // Coalesce's max_gap; two cost models would fight.
                let to = Point { x, y };

                let Some(from) = self.cursor.point() else {
                    // NB: CUP is row;column — y first.
                    w.write_escape(CursorPosition(to.y, to.x))?;
                    self.cursor.point = Some(to);
                    return Ok(());
                };

                if from == to {
                    return Ok(()); // free — the common case (adjacent spans)
                }

                if from.y == to.y {
                    let cup = CursorPosition(to.y, to.x);
                    let cup_cost = cup.cost();
                    if to.x > from.x {
                        let cuf = CursorForward(to.x - from.x);
                        if cuf.cost() < cup_cost {
                            w.write_escape(cuf)?;
                        } else {
                            w.write_escape(cup)?;
                        }
                    } else {
                        let d = from.x - to.x;
                        if d == 1 {
                            w.write(&[Control::BS])?;
                        } else {
                            let cub = CursorBackward(d);
                            if cub.cost() < cup_cost {
                                w.write_escape(cub)?;
                            } else {
                                w.write_escape(cup)?;
                            }
                        }
                    }
                } else if to.x == 0 && to.y == from.y + 1 && to.y < self.height - 1
                // ^ \n at the bottom row scrolls — CUP instead
                {
                    w.write(b"\r\n")?;
                } else {
                    w.write_escape(CursorPosition(to.y, to.x))?;
                }
                self.cursor.point = Some(to);
            }
            Command::Style(style) => {
                if self.cursor.style != style {
                    w.write_escape(SelectGraphicRendition::Diff(self.cursor.style, style))?;
                    self.cursor.style = style;
                }
            }
            Command::Grapheme { grapheme, width } => {
                w.write(grapheme.as_str(arena).as_bytes())?;
                if let Some(c) = self.cursor.as_mut() {
                    c.x += width;
                    // Delayed-wrap semantics differ across terminals once
                    // we've printed the last column — cheap insurance:
                    // forget the cursor, eat one CUP per full-width row.
                    if c.x >= u16::MAX || c.x >= self.width {
                        self.cursor.home();
                    }
                }
            }
            Command::Scroll(ScrollOp {
                top,
                bottom: bot,
                by,
            }) => {
                // Invariant (BCE): terminal bg must be default when this
                // executes — exposed lines are erased with the *current*
                // background color, and our rewritten prev assumes
                // Cell::default(). Presenter calls reset_bg() first.
                if self.cursor.style.background.is_some() {
                    let reset = Style {
                        background: Color::None,
                        ..self.cursor.style
                    };
                    w.write_escape(SelectGraphicRendition::Diff(self.cursor.style, reset))?;
                    self.cursor.style = reset;
                }

                w.write_escape(DECSTBM::Some(top, bot))?;
                if by > 0 {
                    w.write_escape(ScrollUp(by as usize))?
                } else {
                    w.write_escape(ScrollDown((-by) as usize))?
                };
                w.write_escape(DECSTBM::None)?;
                // DECSTBM homes the cursor in some terminals; origin-mode
                // semantics vary. Don't model the zoo:
                self.cursor.home();
            }
        };

        Ok(())
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        // A resize reflows/moves screen content in terminal-specific ways;
        // the tracked position is no longer trustworthy.
        self.cursor.home();
    }

    pub fn clear(&mut self) {
        self.cursor.clear();
    }
}
