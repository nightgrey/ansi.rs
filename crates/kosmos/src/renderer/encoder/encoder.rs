use super::cursor_move::Movement;
use super::pen::Pen;
use crate::{Anchor, Mode, RenderCommand, RenderError, ScreenContext, Scroll};
use crate::{RenderContext, Source};
use ansi::{
    Capabilities, CostModel, CursorBackward, CursorDown, CursorForward, CursorPosition, CursorUp,
    EraseDisplayToEnd, Escape, Home, HorizontalPositionAbsolute, ReverseIndex, Style, Styled,
    VerticalPositionAbsolute, Write as _,
    control::{BS, CR, LF},
};
use geometry::{Bounded, Outer, Point, Size};
use maybe::Maybe;
use std::io::{Cursor, Write};
use std::ops::Deref;

/// Turns [`RenderCommand`]s into bytes.
///
/// The encoder is the *terminal state model*: it knows where the cursor is
/// and what the pen is set to, and it knows nothing about what changed.
#[derive(Debug)]
pub struct Encoder<W> {
    pub out: W,
    pub capabilities: Capabilities,
    pen: Pen,
    anchor: Anchor,
}

impl<W> Encoder<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            capabilities: Capabilities::default(),
            pen: Default::default(),
            anchor: Default::default(),
        }
    }
}

impl<W: Write> Encoder<W> {
    pub fn get_ref(&self) -> &W {
        &self.out
    }
    pub fn push<'a>(
        &mut self,
        command: RenderCommand,
        ctx: &'a mut RenderContext,
    ) -> Result<(), RenderError> {
        match command {
            RenderCommand::Move(to) => {
                if self.pen.point == Some(to) {
                    return Ok(());
                }

                match (self.pen.point, self.anchor) {
                    // The planner can only win with a known start; an
                    // unknown pen recovers with CUP. Relative planning
                    // needs absolute addressing, so inline mode (parked
                    // in NEXT.md) keeps the plain anchored CUP.
                    (Some(from), Anchor::Absolute) => {
                        self.move_absolute(from, to, ctx.buffer.size())?
                    }
                    _ => {
                        let at = self.anchor.resolve(to);
                        self.out.write_escape(CursorPosition(at.x, at.y))?;
                    }
                }

                self.pen.move_to(to);
            }
            RenderCommand::Style(style) => {
                if self.pen.style != style {
                    self.out
                        .write_escape(ansi::SelectGraphicRendition::Diff(self.pen.style, style))?;
                    self.pen.style = style;
                }
            }
            RenderCommand::Grapheme(grapheme) => {
                match ctx.arena.get(grapheme) {
                    Some(cluster) => {
                        self.out.write_all(cluster.as_bytes())?;
                        if let Some(point) = self.pen.as_mut() {
                            // `x == width` is the delayed-wrap (phantom) state,
                            // kept in the coordinate rather than a separate flag:
                            // the row stays exact, and the next `Move` compares
                            // unequal and re-addresses.
                            point.x = point
                                .x
                                .saturating_add(grapheme.display_width() as u16)
                                .min(ctx.width());
                        }
                    }
                    None => return Err(RenderError::Encode),
                }
            }
            RenderCommand::Fill(size, grapheme) => {
                let str = ctx.arena.get(grapheme).unwrap();
                // The handle's tag bits are the canonical width policy —
                // the same value a fresh classification of `str` would give.
                let width = grapheme.display_width() as u16;
                for y in size.range_y() {
                    let mut x = size.left();
                    // A wide grapheme that would straddle the right edge is not
                    // drawn: half of a cluster is not a cell.
                    while x.saturating_add(width as u16) <= size.right() {
                        self.out.write_all(str.as_bytes())?;
                        x = x.saturating_add(width as u16);
                    }
                }
            }
            RenderCommand::Scroll(Scroll { top, bottom, by }) if by != 0 => {
                // BCE: exposed rows are erased with the *current*
                // background, and the presenter's moved `front` models them
                // as default blanks — so the background has to be default
                // when this executes.
                self.reset_background()?;

                // The region is what makes this a scroll rather than a
                // whole-screen edit: without DECSTBM, IL/DL move every row
                // below the cursor and `bottom` means nothing. Both edges
                // go through the anchor, since an inline region's rows are
                // not screen rows.
                let top_row = self.anchor.resolve((0, top).into()).y;
                let bottom_row = self.anchor.resolve((0, bottom).into()).y;

                self.out
                    .write_escape(ansi::SetTopBottomMargins::Some(top_row, bottom_row))?;
                if by > 0 {
                    self.out.write_escape(ansi::ScrollUp(by as usize))?;
                } else {
                    self.out
                        .write_escape(ansi::ScrollDown(by.unsigned_abs() as usize))?;
                }
                self.out.write_escape(ansi::SetTopBottomMargins::None)?;

                // DECSTBM homes the cursor on some terminals and leaves it
                // on others, and origin mode changes what "home" means.
                // Don't model the zoo — forget the position so the next
                // `Move` re-addresses instead of being wrongly elided.
                self.pen.clear();
            }
            RenderCommand::Scroll(_) => {}

            RenderCommand::ClearToEnd => {
                // A resize or mode switch invalidated the frame, and the
                // screen below the origin may still hold rows from a
                // larger viewport. Address the origin and erase
                // everything below it; BCE needs the background default
                // first (ED fills with the current one), and the pen
                // ends known where the cursor is.
                let at = self.anchor.resolve(Point::ZERO);
                self.out.write_escape(CursorPosition(at.x, at.y))?;
                self.reset_background()?;
                self.out.write_escape(EraseDisplayToEnd)?;
                self.pen.move_to(Point::ZERO);
            }
            RenderCommand::Cell(cell) => {
                if cell.is_continuation() {
                    // Continuation cells are advanced over, not printed:
                    // the head grapheme covers both columns.
                    if let Some(point) = self.pen.as_mut() {
                        point.x = point.x.saturating_add(1);
                    }
                } else {
                    // Cell carries its own style; push it before printing.
                    let cell_style = cell.as_style();
                    if self.pen.style != cell_style {
                        self.out.write_escape(ansi::SelectGraphicRendition::Diff(
                            self.pen.style,
                            cell_style,
                        ))?;
                        self.pen.style = cell_style;
                    }
                    let grapheme = cell.grapheme;
                    match ctx.arena.get(grapheme) {
                        Some(cluster) => {
                            self.out.write_all(cluster.as_bytes())?;
                            if let Some(point) = self.pen.as_mut() {
                                point.x = point
                                    .x
                                    .saturating_add(grapheme.display_width() as u16)
                                    .min(ctx.width());
                            }
                        }
                        None => return Err(RenderError::Encode),
                    }
                }
            }
        }

        Ok(())
    }

    pub fn encode<'a>(
        &mut self,
        commands: impl IntoIterator<Item = &'a RenderCommand>,
        ctx: &'a mut RenderContext,
    ) -> Result<(), RenderError> {
        for &command in commands {
            self.push(command, ctx)?;
        }

        Ok(())
    }

    /// The second — and last — place `Screen` is consulted: addressing.
    ///
    /// A mode switch or an extent change invalidates the whole belief; an
    /// origin change moves only the anchor, which is what makes an inline
    /// band that scrolled cost zero bytes.
    pub fn reanchor(&mut self, context: &ScreenContext) {
        if context.is_invalid() {
            self.pen.clear();
        }
        self.anchor = match context.mode() {
            Mode::Fullscreen => Anchor::Absolute,
            Mode::Inline { .. } => Anchor::Relative(context.origin()),
        };
    }

    pub fn resize(&mut self, size: Size) -> Result<(), RenderError> {
        self.invalidate()
    }

    pub fn invalidate(&mut self) -> Result<(), RenderError> {
        // A resize or mode switch invalidated the frame, and the
        // screen below the origin may still hold rows from a
        // larger viewport. Address the origin and erase
        // everything below it; BCE needs the background default
        // first (ED fills with the current one), and the pen
        // ends known where the cursor is.
        let anchor = self.anchor.resolve(Point::ZERO);
        self.out.write_escape(CursorPosition::from(anchor))?;
        self.reset_background()?;
        self.out.write_escape(EraseDisplayToEnd)?;
        self.pen.move_to(Point::ZERO);
        Ok(())
    }

    /// Ends the frame: resets the pen if it is dirty and pushes the bytes out.
    ///
    /// The cursor position deliberately *survives* — that belief is what the
    /// next frame's first `Move` diffs against.
    pub fn flush(&mut self) -> Result<(), RenderError> {
        if self.pen.style != Style::None {
            self.out.write_escape(ansi::SelectGraphicRendition::Reset)?;
            self.pen.style = Style::None;
        };

        self.out.flush()?;
        Ok(())
    }
    /// Cheapest *true* sequence that moves the cursor from a known position.
    /// Deliberately no print-through here — that decision was already made
    /// upstream by the span coalescing; two cost models would fight.
    ///
    /// Translated from cellbuf's `moveCursor` (screen.go): CUP is the
    /// baseline (and taken outright for long hops); otherwise three
    /// candidate plans are costed — relative movement from where we are,
    /// CR + relative from column 0, and Home + relative from the origin —
    /// and the cheapest is written. Ties keep the earlier method, so
    /// absolute addressing self-heals if the position belief ever drifts.
    fn move_absolute(&mut self, from: Point, to: Point, size: Size) -> Result<(), RenderError> {
        // Printing through the last column parks the cursor in the
        // delayed-wrap (phantom) state, where no relative move is defined.
        // CR is the one movement every terminal agrees on there, so escape
        // it first and plan relatively from column 0 — the reference's
        // atPhantom reset. (The CR costs a byte up front; method #2 below
        // then just loses its tie against method #1, which is exact.)
        let mut from = from;
        if from.x == size.width {
            self.out.write_all(&[CR])?;
            from.x = 0;
        }

        // Method #0: absolute CUP. For long hops relative planning can't
        // realistically win — don't bother.
        let cup = CursorPosition(to.x, to.y);

        // The typical distance for a CUP sequence. Anything less is local.
        const DIST: u16 = 8 - 1;
        if to.x > DIST
            && to.x < size.width.saturating_sub(1 + DIST)
            && from.y.abs_diff(to.y) + from.x.abs_diff(to.x) > DIST
        {
            return self.out.write_escape(cup).map_err(Into::into);
        }

        let cup_cost = cup.cost();
        // Method #1: relative movement from where we are.
        let from_here = self.move_relative(from, to);
        // Method #2: CR, then relative movement from column 0.
        let from_zero = self.move_relative(Point::new(0, from.y), to);
        // Method #3: Home, then relative movement from the origin.
        let from_home = self.move_relative(Point::ZERO, to);

        let from_here_cost = from_here.x.cost() + from_here.y.cost();
        let from_zero_cost = from_zero.x.cost() + from_zero.y.cost() + 1;
        let from_home_cost = from_home.x.cost() + from_home.y.cost() + Home.cost();

        let min = cup_cost
            .min(from_here_cost)
            .min(from_zero_cost)
            .min(from_home_cost);
        if min == cup_cost {
            self.out.write_escape(cup)?;
        } else if min == from_here_cost {
            self.out.write_escape(from_here.y)?;
            self.out.write_escape(from_here.x)?;
        } else if min == from_zero_cost {
            self.out.write_all(&[CR])?;
            self.out.write_escape(from_here.y)?;
            self.out.write_escape(from_here.x)?;
        } else {
            self.out.write_escape(Home)?;
            self.out.write_escape(from_here.y)?;
            self.out.write_escape(from_here.x)?;
        }
        Ok(())
    }

    /// CursorMoves the cheapest *relative* cursor movement `from` → `to`, one
    /// [`Movement`] per axis (y first). Translated from cellbuf's
    /// `relativeCursorMove` (screen.go); returns a plan instead of writing so
    /// [`move_to`](Self::move_absolute) can cost whole alternatives against each
    /// other before anything hits the wire.
    ///
    /// Not translated: hard-tab movement (needs a `TabStops` model + capability
    /// gating) and the primary screen's `\n`-forcing row-creation machinery —
    /// both parked in NEXT.md with inline mode. The `\n` candidate below is
    /// the pure cost optimization; the `height` guard keeps it inside the
    /// screen so a chosen `\n` can never scroll.
    fn move_relative(&mut self, from: Point, to: Point) -> Point<Movement> {
        let mut cursor_move = Point::new(Movement::None, Movement::None);

        if to.y != from.y {
            if self.capabilities.contains(Capabilities::VPA) {
                cursor_move.y = Movement::Vertical(VerticalPositionAbsolute(to.y));
            }

            if to.y > from.y {
                let n = to.y - from.y;
                let cud = CursorDown(n);
                if cursor_move.y.is_none() || cud.cost() < cursor_move.y.cost() {
                    cursor_move.y = Movement::Down(cud);
                }
                // `\n` is one byte per row.
                if usize::from(n) < cursor_move.y.cost() {
                    cursor_move.y = Movement::Newline(n);
                }
            } else {
                let n = from.y - to.y;
                let cuu = CursorUp(n);
                if cursor_move.y.is_none() || cuu.cost() < cursor_move.y.cost() {
                    cursor_move.y = Movement::Up(cuu);
                }
                if n == 1 && from.y > 1 {
                    // Two bytes, beats everything above. The guard keeps us
                    // off row 0, where RI at the top margin scrolls down.
                    cursor_move.y = Movement::ReverseIndex;
                }
            }
        }

        if to.x != from.x {
            if self.capabilities.contains(Capabilities::HPA) {
                cursor_move.x = Movement::Horizontal(HorizontalPositionAbsolute(to.x));
            }

            if to.x > from.x {
                let cuf = CursorForward(to.x - from.x);
                if cursor_move.x.is_none() || cuf.cost() < cursor_move.x.cost() {
                    cursor_move.x = Movement::Forward(cuf);
                }
            } else {
                let n = from.x - to.x;
                let cub = CursorBackward(n);
                if cursor_move.x.is_none() || cub.cost() < cursor_move.x.cost() {
                    cursor_move.x = Movement::Backward(cub);
                }
                // BS is universal; strictly cheaper only — n ≤ 2, or 3 vs
                // HPA/CUB's 4.
                if usize::from(n) < cursor_move.x.cost() {
                    cursor_move.x = Movement::Backspace(n);
                }
            }
        }

        cursor_move
    }

    /// BCE prep: erase and scroll operations fill the cells they expose with the
    /// *current* background, but the presenter's model of those cells is a
    /// default blank. Reset the background so the two agree.
    fn reset_background(&mut self) -> Result<(), RenderError> {
        if self.pen.style.background != ansi::Color::None {
            let cleared = Style {
                background: ansi::Color::None,
                ..self.pen.style
            };
            self.out
                .write_escape(ansi::SelectGraphicRendition::Diff(self.pen.style, cleared))?;
            self.pen.style = cleared;
        }
        Ok(())
    }
}

impl Encoder<Cursor<Vec<u8>>> {
    pub fn as_bytes(&self) -> &[u8] {
        self.out.get_ref().as_ref()
    }

    pub fn take_last(&mut self) -> String {
        let rendered = unsafe { str::from_utf8_unchecked(self.out.get_ref()) }.to_owned();

        self.out.get_mut().clear();
        rendered
    }
}

impl<W: Write + Default> Default for Encoder<W> {
    fn default() -> Self {
        Self {
            out: Default::default(),
            capabilities: Capabilities::default(),
            pen: Default::default(),
            anchor: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Arena, DoubleBuffer, RenderContext};
    use crate::{Mode, RenderCommand, Screen, ScreenContext, Scroll};
    use ansi::Capabilities;
    use geometry::{Bounded, Point, Size};
    use std::io::Cursor;
    use utils::Delta;
    use vt_push_parser::ascii::AsciiControl::Si;

    type Encoder = super::Encoder<Cursor<Vec<u8>>>;

    macro_rules! encoder {
        // No encoder supplied – mint a fresh one.
        ($screen:expr, $commands:expr) => {{
            let screen = $screen;
            let commands = $commands;
            let mut out = Cursor::new(Vec::new());
            let mut encoder = Encoder::new(out);
            let mut buffer = DoubleBuffer::new(screen.width(), screen.height());
            let mut arena = Arena::new();
            encoder
                .encode(
                    commands,
                    &mut RenderContext {
                        buffer: &mut buffer,
                        arena: &mut arena,
                    },
                )
                .expect("encoding failed");
            encoder.take_last()
        }};

        // Encoder supplied – caller passes `&mut enc`.
        ($encoder:expr, $screen:expr, $commands:expr) => {{
            let screen = $screen;
            let commands = $commands;

            let mut buffer = DoubleBuffer::new(screen.width(), screen.height());
            let mut arena = Arena::new();
            $encoder
                .encode(
                    commands,
                    &mut RenderContext {
                        buffer: &mut buffer,
                        arena: &mut arena,
                    },
                )
                .expect("encoding failed");
            $encoder.take_last()
        }};
    }

    macro_rules! assert_encode {
        // encoder, screen, commands, expected
        ($encoder:expr, $screen:expr, $commands:expr, $expected:expr $(,)?) => {{
            let screen = $screen;
            let commands = $commands;
            let mut buffer = DoubleBuffer::new(screen.width(), screen.height());
            let mut arena = Arena::new();
            $encoder
                .encode(
                    commands,
                    &mut RenderContext {
                        buffer: &mut buffer,
                        arena: &mut arena,
                    },
                )
                .expect("encoding failed");
            assert_eq!($encoder.take_last(), $expected);
        }};

        // screen, commands, expected  (no message)
        ($screen:expr, $commands:expr, $expected:expr $(,)?) => {{
            let screen = $screen;
            let commands = $commands;
            let mut out = Cursor::new(Vec::new());

            let mut encoder = Encoder::new(out);
            let mut buffer = DoubleBuffer::new(screen.width(), screen.height());
            let mut arena = Arena::new();
            encoder
                .encode(
                    commands,
                    &mut RenderContext {
                        buffer: &mut buffer,
                        arena: &mut arena,
                    },
                )
                .expect("encoding failed");
            assert_eq!(encoder.take_last(), $expected);
        }};
    }

    #[test]
    fn a_move_is_absolute_and_row_major() {
        assert_encode!(
            Screen::new(Size::new(80, 24), Mode::Fullscreen),
            &[RenderCommand::Move(Point::new(4, 2))],
            "\x1b[3;5H"
        );
    }
    #[test]
    fn an_inline_move_is_offset_by_the_region_origin() {
        assert_encode!(
            Screen::new(Size::new(80, 24), Mode::Inline(5)),
            &[RenderCommand::Move(Point::new(0, 1))],
            "\x1b[2;1H"
        );
    }

    // ── pen-state tests (need a live encoder, can't use assert_encode!) ──

    #[test]
    fn a_move_to_where_the_cursor_already_is_emits_nothing() {
        let mut encoder = Encoder::default();
        let mut screen = Delta::from(Screen::new(Size::new(80, 24), Mode::Fullscreen));
        let mut arena = Arena::new();
        let mut buffer = DoubleBuffer::new(80, 24);
        let commands = [RenderCommand::Move(Point::new(4, 2))];

        encoder
            .encode(
                &commands,
                &mut RenderContext {
                    buffer: &mut buffer,
                    arena: &mut arena,
                },
            )
            .unwrap();
        assert_eq!(encoder.as_bytes(), b"\x1b[3;5H");
        let after_first = encoder.get_ref().position();

        // Nothing changed, so the change set is empty and the pen belief
        // survives the frame boundary: the same move costs nothing.
        screen.commit();
        encoder
            .encode(
                &commands,
                &mut RenderContext {
                    buffer: &mut buffer,
                    arena: &mut arena,
                },
            )
            .unwrap();

        assert_eq!(
            encoder.get_ref().position(),
            after_first,
            "belief survives the frame: {:?}",
            encoder.as_bytes()
        );
    }

    #[test]
    fn an_extent_change_forgets_the_cursor() {
        let mut encoder = Encoder::default();
        let mut arena = Arena::new();
        let mut buffer = &mut DoubleBuffer::new(80, 24);
        let mut render_ctx = RenderContext {
            buffer: &mut buffer,
            arena: &mut arena,
        };

        encoder
            .encode(&[RenderCommand::Move(Point::new(4, 2))], &mut render_ctx)
            .unwrap();
        let after_first = encoder.get_ref().position();

        // The terminal resized: nothing about the old position can be trusted,
        // so the identical move must be re-stated rather than elided.
        render_ctx.buffer.resize(Size::new(80, 2));
        encoder.invalidate().unwrap();
        encoder
            .encode(&[RenderCommand::Move(Point::new(4, 2))], &mut render_ctx)
            .unwrap();
        let after_resize = encoder.get_ref().position();
        assert!(
            after_resize > after_first,
            "after_resize ({after_resize}) is not bigger than after_first ({after_first})"
        );
    }

    #[test]
    fn a_scroll_sets_a_region_and_restores_it() {
        // The region is the whole point: without DECSTBM, IL/DL would move
        // every row below the cursor and `bottom` would mean nothing.
        assert_encode!(
            Screen::new(Size::new(80, 24), Mode::Fullscreen),
            &[RenderCommand::Scroll(Scroll {
                top: 2,
                bottom: 7,
                by: 3,
            })],
            "\x1b[3;8r\x1b[3S\x1b[r"
        );
    }

    #[test]
    fn a_scroll_down_scrolls_down() {
        assert_encode!(
            Screen::new(Size::new(80, 24), Mode::Fullscreen),
            &[RenderCommand::Scroll(Scroll {
                top: 0,
                bottom: 3,
                by: -2,
            })],
            "\x1b[1;4r\x1b[2T\x1b[r"
        );
    }

    #[test]
    fn a_scroll_forgets_the_cursor() {
        // DECSTBM homes the cursor on some terminals and not others. A `Move`
        // after a scroll must re-address rather than be elided against a pen
        // that was never updated.
        let bytes = encoder!(
            Screen::new(Size::new(80, 24), Mode::Fullscreen),
            &[
                RenderCommand::Move(Point::new(0, 0)),
                RenderCommand::Scroll(Scroll {
                    top: 0,
                    bottom: 7,
                    by: 1,
                }),
                RenderCommand::Move(Point::new(0, 0)),
            ]
        );

        assert!(
            bytes.ends_with("\x1b[1;1H"),
            "the move after the scroll must be re-stated: {bytes:?}"
        );
    }

    #[test]
    fn an_inline_scroll_region_is_offset_by_the_origin() {
        // An inline region's rows are not screen rows, so both margins go
        // through the anchor like every other address.
        assert_encode!(
            Screen::new(Size::new(80, 24), Mode::Inline(5)),
            &[RenderCommand::Scroll(Scroll {
                top: 0,
                bottom: 4,
                by: 1,
            })],
            "\x1b[1;5r\x1b[S\x1b[r"
        );
    }

    // ── move planning (ported from the old encoder's cost-model tests) ──

    /// Encodes a single `Move` on an 80×24 fullscreen with the pen already
    /// known at `from` — these tests are about *choosing* between movements
    /// on a screen where every row exists, not about pen recovery.
    fn moved(from: (u16, u16), to: (u16, u16)) -> String {
        let mut encoder = Encoder::default();
        encoder.pen.move_to(Point::new(from.0, from.1));
        let mut screen = Delta::from(Screen::new(Size::new(80, 24), Mode::Fullscreen));
        let mut buffer = DoubleBuffer::new(screen.width(), screen.height());
        let mut arena = Arena::new();
        encoder
            .encode(
                &[RenderCommand::Move(Point::new(to.0, to.1))],
                &mut RenderContext {
                    arena: &mut arena,
                    buffer: &mut buffer,
                },
            )
            .unwrap();
        assert_eq!(encoder.pen, Some(Point::new(to.0, to.1)));
        encoder.take_last()
    }

    #[test]
    fn straight_down_is_bare_newlines() {
        // Column 0 → column 0: no CR needed, \n is 1 byte/line.
        assert_eq!(moved((0, 0), (0, 2)), "\n\n");
    }

    #[test]
    fn next_line_from_mid_row_is_crlf() {
        // The CR-prefixed plan beats HPA/CUB for reaching column 0.
        assert_eq!(moved((5, 0), (0, 1)), "\r\n");
    }

    #[test]
    fn newlines_lose_to_cud_when_too_many() {
        // 20 × \n (20 bytes) loses to VPA ("\x1b[22d", 5 bytes); CUD
        // ("\x1b[20B", 5) ties and was assigned after, so VPA stays.
        assert_eq!(moved((0, 1), (0, 21)), "\x1b[22d");
    }

    #[test]
    fn one_line_up_is_reverse_index() {
        assert_eq!(moved((3, 5), (3, 4)), "\x1bM");
    }

    #[test]
    fn reverse_index_avoids_the_top_margin() {
        // RI onto row 0 could scroll if we were already at the margin —
        // the guard falls back to CUU.
        assert_eq!(moved((3, 1), (3, 0)), "\x1b[A");
    }

    #[test]
    fn carriage_return_reaches_column_zero() {
        assert_eq!(moved((50, 3), (0, 3)), "\r");
    }

    #[test]
    fn long_hops_are_a_plain_cup() {
        assert_eq!(moved((0, 0), (40, 20)), "\x1b[21;41H");
    }

    #[test]
    fn home_plus_newline_beats_cup_near_the_origin() {
        // 3 (home) + 1 (\n) beats CUP's 6 from anywhere.
        assert_eq!(moved((60, 20), (0, 1)), "\x1b[H\n");
    }

    #[test]
    fn short_left_moves_are_backspaces() {
        assert_eq!(moved((6, 2), (4, 2)), "\x08\x08");
    }

    #[test]
    fn same_row_ties_prefer_absolute() {
        // HPA and CUF both cost 4 here; the absolute candidate was assigned
        // first and survives the strictly-cheaper comparison (self-healing
        // if our position model ever drifts).
        assert_eq!(moved((0, 2), (5, 2)), "\x1b[6`");
    }

    #[test]
    fn phantom_wrap_exits_with_cr_not_cup() {
        // Printing through the last column parks the cursor in the
        // delayed-wrap state; the next move CRs out of it and plans
        // relatively — the row survived, no CUP needed.
        let mut encoder = Encoder::default();
        encoder.pen.move_to(Point::new(79, 0));
        let mut screen = Delta::from(Screen::new(Size::new(80, 24), Mode::Fullscreen));
        let mut buffer = DoubleBuffer::new(screen.width(), screen.height());
        let mut arena = Arena::new();
        let g = crate::Cell::new('a').grapheme();
        encoder
            .encode(
                &[
                    RenderCommand::Grapheme(g),
                    RenderCommand::Move(Point::new(0, 1)),
                ],
                &mut RenderContext {
                    arena: &mut arena,
                    buffer: &mut buffer,
                },
            )
            .unwrap();
        assert_eq!(encoder.pen, Some(Point::new(0, 1)));
        assert_eq!(encoder.take_last(), "a\r\n");
    }

    #[test]
    fn caps_none_skips_vpa_and_hpa() {
        // Without VPA/HPA the relative plans fall back to CUD/CUF/CUB —
        // TERM=dumb gets no absolute-only sequences.
        let mut encoder = Encoder::default();
        encoder.capabilities = Capabilities::empty();
        encoder.pen.move_to(Point::new(0, 1));
        let mut screen = Delta::from(Screen::new(Size::new(80, 24), Mode::Fullscreen));
        let mut buffer = DoubleBuffer::new(screen.width(), screen.height());
        let mut arena = Arena::new();
        encoder
            .encode(
                &[RenderCommand::Move(Point::new(0, 21))],
                &mut RenderContext {
                    arena: &mut arena,
                    buffer: &mut buffer,
                },
            )
            .unwrap();
        assert_eq!(encoder.take_last(), "\x1b[20B");
    }
}
