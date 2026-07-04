use std::{io};
use ansi::{Color, ColorAttribute, Control, CostModel, CursorBackward, CursorForward, CursorPosition, ScrollDown, ScrollUp, SelectGraphicRendition, Style, DECSTBM};
use geometry::Point;
use maybe::Maybe;
use crate::Graphemes;
use crate::presenter::{Command};
use crate::presenter::cursor::Cursor;

pub struct Encoder {
    /// `None` = unknown (startup, resize, post-scroll, post-wrap) → next MoveTo is a
    /// full CUP. Four bytes buys us out of a compatibility swamp.
    cursor: Cursor,
    height: u16,
    // Encoder doesn't strictly need width; the wrap-insurance above only
    // fires via the Presenter knowing better. Conservative placeholder:
    width: u16,
}

impl Encoder {
    pub fn new(width: u16, height: u16) -> Self {
        Self { cursor: Cursor::default(), height, width }
    }

    pub fn encode(&mut self, cmd: Command, w: &mut (impl io::Write + ansi::Write)) -> io::Result<()> {
        match cmd {
            Command::MoveTo { x, y } => {
                // Cheapest *true* sentence that moves the cursor. Deliberately no
                // print-through here — that decision was already made upstream by
                // Coalesce's max_gap; two cost models would fight.
                let to = Point { x, y };

                let Some(from) = self.cursor.point() else {
                    w.write_escape(CursorPosition(to.x, to.y))?;
                    self.cursor.point = Some(to);
                    return Ok(());
                };

                if from == to {
                    return Ok(()); // free — the common case (adjacent spans)
                }

                if from.y == to.y {
                    let cup = CursorPosition(to.x, to.y);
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
                            w.write(&[Control::BS as u8])?;
                        } else {
                            let cub = CursorBackward(d);
                            if cub.cost() < cup_cost {
                                w.write_escape(cub)?;
                            } else {
                                w.write_escape(cup)?;
                            }
                        }
                    }
                } else if to.x == 0
                    && to.y == from.y + 1
                    && to.y < self.height - 1
                // ^ \n at the bottom row scrolls — CUP instead
                {
                    w.write(b"\r\n")?;
                } else {
                    w.write_escape(CursorPosition(to.x, to.y))?;
                }
                self.cursor.point = Some(to);

            },
            Command::Style(style) => {
                if self.cursor.style != style {
                    w.write_escape(SelectGraphicRendition::Diff(self.cursor.style, style))?;
                    self.cursor.style = style;
                }
            }
            Command::Grapheme { grapheme, width } => {
                // @TODO: Arena?
                let arena = Graphemes::new();
                w.write(grapheme.as_str(&arena).as_bytes())?;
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
            Command::Scroll { top, bottom: bot, by } => {
                // Invariant (BCE): terminal bg must be default when this
                // executes — exposed lines are erased with the *current*
                // background color, and our rewritten prev assumes
                // Cell::default(). Presenter calls reset_bg() first.
                if self.cursor.style.background.is_some() {
                    w.write_escape(ColorAttribute::Background(Color::None))?;
                    self.cursor.style.background = Color::None;
                }


                w.write_escape(DECSTBM::Some(top, bot))?;
                let _ = if by > 0 {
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
    }

    pub fn clear(&mut self) {
        self.cursor.clear();
    }
}

