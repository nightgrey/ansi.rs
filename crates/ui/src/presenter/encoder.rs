use crate::Graphemes;
use crate::presenter::pen::Pen;
use crate::presenter::{Command, ScrollCommand};
use ansi::{Color, Control, CostModel, CursorBackward, CursorForward, CursorPosition, DECSTBM, ScrollDown, ScrollUp, SelectGraphicRendition, Style, Escape};
use geometry::Point;
use maybe::Maybe;
use std::io;
use std::io::Write;
use taffy::prelude::fr;

#[derive(Clone, Copy, Default)]
struct EncoderOptions {
    /// Whether to use relative cursor movements. This is useful when alt-screen is not used or when using inline mode.
    relative_cursor: bool,
    alt_screen: bool,
    // MapNL whether we have ONLCR mapping enabled. When we set the terminal to
    // raw mode, the ONLCR mode gets disabled. ONLCR maps any newline/linefeed
    // (`\n`) character to carriage return + line feed (`\r\n`).
    onclr: bool,
}

/// Turns [`Command`]s into the cheapest escape sequences that realize them,
/// tracking the terminal state (cursor position, SGR) needed to do so.
///
/// It models the terminal's screen, so it knows the screen's geometry:
/// `height` decides when `\r\n` would scroll, `width` when printing reaches
/// the delayed-wrap column.
pub struct Encoder {
    /// `None` = unknown (startup, resize, post-scroll, post-wrap) → next MoveTo is a
    /// full CUP. Four bytes buys us out of a compatibility swamp.
    pen: Pen,
    height: u16,
    width: u16,
    scroll_height: u16,
    options: EncoderOptions,
}

impl Encoder {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            pen: Pen::default(),
            height,
            width,
            scroll_height: height,
            options: EncoderOptions::default(),
        }
    }

    pub fn with_options(mut self, options: EncoderOptions) -> Self {
        self.options = options;
        self
    }

    pub fn encode(
        &mut self,
        cmd: Command,
        arena: &Graphemes,
        w: &mut (impl io::Write + ansi::Write),
    ) -> io::Result<()> {
        match cmd {
            Command::Move { x, y } => {
                // Cheapest *true* sentence that moves the cursor. Deliberately no
                // print-through here — that decision was already made upstream by
                // Coalesce's max_gap; two cost models would fight.
                let to = Point { x, y };

                let Some(from) = self.pen.point() else {
                    // NB: CUP is row;column — y first.
                    w.write_escape(CursorPosition(to.y, to.x))?;
                    self.pen.point = Some(to);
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
                self.pen.point = Some(to);
            }
            Command::Style(style) => {
                if self.pen.style != style {
                    w.write_escape(SelectGraphicRendition::Diff(self.pen.style, style))?;
                    self.pen.style = style;
                }
            }
            Command::Grapheme { grapheme, width } => {
                w.write(grapheme.as_str(arena).as_bytes())?;
                if let Some(c) = self.pen.as_mut() {
                    c.x += width;
                    // Delayed-wrap semantics differ across terminals once
                    // we've printed the last column — cheap insurance:
                    // forget the cursor, eat one CUP per full-width row.
                    if c.x >= u16::MAX || c.x >= self.width {
                        self.pen.home();
                    }
                }
            }
            Command::Scroll(ScrollCommand {
                top,
                bottom: bot,
                by,
            }) => {
                // Invariant (BCE): terminal bg must be default when this
                // executes — exposed lines are erased with the *current*
                // background color, and our rewritten prev assumes
                // Cell::default(). Presenter calls reset_bg() first.
                if self.pen.style.background.is_some() {
                    let reset = Style {
                        background: Color::None,
                        ..self.pen.style
                    };
                    w.write_escape(SelectGraphicRendition::Diff(self.pen.style, reset))?;
                    self.pen.style = reset;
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
                self.pen.home();
            }
        };

        Ok(())
    }



    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        // A resize reflows/moves screen content in terminal-specific ways;
        // the tracked position is no longer trustworthy.
        self.pen.home();
    }

    pub fn clear(&mut self) {
        self.pen.clear();
    }

    // @TODO: Translate from `/home/nico/Developer/@ref/x/cellbuf/screen.go` @ L38
    // fn relative_move(&mut self, mut from: Point, to: Point, w: &mut (impl io::Write + ansi::Write)) -> io::Result<()> {
    //     let (width, height) = (self.width, self.height);
    //
    //     enum Command {
    //         None,
    //         Vpa(ansi::VerticalPositionAbsolute),
    //         Hpa(ansi::HorizontalPositionAbsolute),
    //         Cud(ansi::CursorDown),
    //         Cuu(ansi::CursorUp),
    //         Tabs(usize),
    //         Nl(usize),
    //         ReverseIndex,
    //     }
    //     impl Command {
    //         pub fn is_none(&self) -> bool {
    //             matches!(self, Command::None)
    //         }
    //
    //         pub fn is_some(&self) -> bool {
    //             !self.is_none()
    //         }
    //
    //         pub fn cost(&self) -> usize {
    //             match self {
    //                 Command::None => usize::MAX,
    //                 Command::Vpa(c) => c.cost(),
    //                 Command::Cud(c) => c.cost(),
    //                 Command::Cuu(c) => c.cost(),
    //                 Command::Nl(n) => *n,
    //                 Command::ReverseIndex => 1,
    //             }
    //         }
    //     }
    //
    //     impl Escape for Command {
    //         fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
    //             match self {
    //                 Command::None => Ok(()),
    //                 Command::Vpa(c) => Escape::escape(c, w),
    //                 Command::Cud(c) => Escape::escape(c, w),
    //                 Command::Cuu(c) => Escape::escape(c, w),
    //                 Command::Nl(n) => w.write_all(&[Control::LF; *n]),
    //                 Command::ReverseIndex => w.write_all(&[Control::CSI, b'M']),
    //             }
    //         }
    //     }
    //
    //     if from.y != to.y {
    //         let mut command = Command::None;
    //         if !self.options.relative_cursor {
    //             command = Command::Vpa(ansi::VerticalPositionAbsolute(to.y + 1));
    //         }
    //
    //         // OPTIM: Use [ansi.LF] and [ansi.ReverseIndex] as optimizations.
    //         if to.y > from.y {
    //             let n = to.y - from.y;
    //             let cud = ansi::CursorDown(n);
    //
    //             if command.is_none() || cud.cost() < command.cost() {
    //                 command = Command::Cud(cud);
    //             }
    //             let shouldScroll = !self.options.alt_screen && from.y+n >= self.scroll_height;
    //
    //             if shouldScroll || (from.y+n < height && n < command.cost()) {
    //                 // TODO: Ensure we're not unintentionally scrolling the screen down.
    //                 command = Command::Nl(n as usize);
    //                 self.scroll_height = self.scroll_height.max(from.y+n);
    //
    //                 if self.options.onclr {
    //                     from.x = 0
    //                 }
    //             }
    //         } else if to.y < from.y {
    //             let n = from.y - to.y;
    //             let cuu = ansi::CursorUp(n);
    //             if command.is_none() || cuu.cost() < command.cost() {
    //                 command = Command::Cuu(cuu);
    //             }
    //             if n == 1 && from.y-1 > 0 {
    //                 // TODO: Ensure we're not unintentionally scrolling the screen up.
    //                 command = Command::ReverseIndex;
    //             }
    //         }
    //
    //         w.write_escape(command)?;
    //     }
    //
    //     if tx != fx { //nolint:nestif
    //         var xseq string
    //         if s.caps.Contains(capHPA) && !s.opts.RelativeCursor {
    //             xseq = ansi.HorizontalPositionAbsolute(tx + 1)
    //         }
    //
    //         if tx > fx {
    //             n := tx - fx
    //             if useTabs {
    //                 var tabs int
    //                 var col int
    //                 for col = fx; s.tabs.Next(col) <= tx; col = s.tabs.Next(col) {
    //                     tabs++
    //                     if col == s.tabs.Next(col) || col >= width-1 {
    //                         break
    //                     }
    //                 }
    //
    //                 if tabs > 0 {
    //                     cht := ansi.CursorHorizontalForwardTab(tabs)
    //                     tab := strings.Repeat("\t", tabs)
    //                     if false && s.caps.Contains(capCHT) && len(cht) < len(tab) {
    //                         //nolint:godox
    //                         // TODO: The linux console and some terminals such as
    //                         // Alacritty don't support [ansi.CHT]. Enable this when
    //                         // we have a way to detect this, or after 5 years when
    //                         // we're sure everyone has updated their terminals :P
    //                         seq.WriteString(cht)
    //                     } else {
    //                         seq.WriteString(tab)
    //                     }
    //
    //                     n = tx - col
    //                     fx = col
    //                 }
    //             }
    //
    //             if cuf := ansi.CursorForward(n); xseq == "" || len(cuf) < len(xseq) {
    //                 xseq = cuf
    //             }
    //
    //             // If we have no attribute and style changes, overwrite is cheaper.
    //             var ovw string
    //             if overwrite && ty >= 0 {
    //                 for i := 0; i < n; i++ {
    //                     cell := s.newbuf.Cell(fx+i, ty)
    //                     if cell != nil && cell.Width > 0 {
    //                         i += cell.Width - 1
    //                         if !cell.Style.Equal(&s.cur.Style) || !cell.Link.Equal(&s.cur.Link) {
    //                             overwrite = false
    //                             break
    //                         }
    //                     }
    //                 }
    //             }
    //
    //             if overwrite && ty >= 0 {
    //                 for i := 0; i < n; i++ {
    //                     cell := s.newbuf.Cell(fx+i, ty)
    //                     if cell != nil && cell.Width > 0 {
    //                         ovw += cell.String()
    //                         i += cell.Width - 1
    //                     } else {
    //                         ovw += " "
    //                     }
    //                 }
    //             }
    //
    //             if overwrite && len(ovw) < len(xseq) {
    //                 xseq = ovw
    //             }
    //         } else if tx < fx {
    //             n := fx - tx
    //             if useTabs && s.caps.Contains(capCBT) {
    //                 // VT100 does not support backward tabs [ansi.CBT].
    //
    //                 col := fx
    //
    //                 var cbt int // cursor backward tabs count
    //                 for s.tabs.Prev(col) >= tx {
    //                     col = s.tabs.Prev(col)
    //                     cbt++
    //                     if col == s.tabs.Prev(col) || col <= 0 {
    //                     break
    //                     }
    //                 }
    //
    //                 if cbt > 0 {
    //                     seq.WriteString(ansi.CursorBackwardTab(cbt))
    //                     n = col - tx
    //                 }
    //             }
    //
    //             if cub := ansi.CursorBackward(n); xseq == "" || len(cub) < len(xseq) {
    //                 xseq = cub
    //             }
    //
    //             if useBackspace && n < len(xseq) {
    //                 xseq = strings.Repeat("\b", n)
    //             }
    //         }
    //
    //         seq.WriteString(xseq)
    //     }
    //
    //     return seq.String()
    // }
}
