use super::pen::Pen;
use crate::next::{Anchor, FrameContext, Mode, RenderCommand, RenderError, Scroll};
use ansi::{Capabilities, Style, Write as _};
use geometry::{Bounded, Outer};
use std::io::{Cursor, Write};
use std::ops::Deref;
use unicode_width::UnicodeWidthStr;

/// Turns [`RenderCommand`]s into bytes.
///
/// The encoder is the *terminal state model*: it knows where the cursor is
/// and what the pen is set to, and it knows nothing about what changed. Its
/// belief is separate from [`Geometry`] on purpose — **one is intent, the
/// other is belief, and they are wrong in different ways.**
///
#[derive(Debug)]
pub struct Encoder<W: Write> {
    pub(crate) out: W,
    pub capabilities: Capabilities,
    pen: Pen,
    anchor: Anchor,
}

impl<W: Write + ansi::Write> Encoder<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            capabilities: Capabilities::default(),
            pen: Default::default(),
            anchor: Default::default(),
        }
    }

    pub fn encode<'a>(
        &mut self,
        commands: impl IntoIterator<Item = &'a RenderCommand>,
        ctx: &'a mut FrameContext,
    ) -> Result<(), RenderError> {
        self.reanchor(ctx);

        let width = ctx.width();

        for &command in commands {
            match command {
                RenderCommand::Move(to) => {
                    if self.pen.point == Some(to) {
                        continue;
                    }

                    let at = self.anchor.resolve(to);
                    self.out.write_escape(ansi::CursorPosition(at.x, at.y))?;

                    self.pen.move_to(to);
                }
                RenderCommand::Style(style) => {
                    if self.pen.style != style {
                        self.out.write_escape(ansi::SelectGraphicRendition::Diff(
                            self.pen.style,
                            style,
                        ))?;
                        self.pen.style = style;
                    }
                }
                RenderCommand::Put(grapheme) => {
                    match ctx.arena.get(grapheme) {
                        Some(cluster) => {
                            self.out.write_all(cluster.as_bytes())?;
                            if let Some(point) = self.pen.as_mut() {
                                // `x == width` is the delayed-wrap (phantom) state,
                                // kept in the coordinate rather than a separate flag:
                                // the row stays exact, and the next `Move` compares
                                // unequal and re-addresses.
                                point.x = point.x.saturating_add(cluster.width() as u16).min(width);
                            }
                        }
                        None => return Err(RenderError::Encode),
                    }
                }
                RenderCommand::Fill(size, grapheme) => {
                    let str = ctx.arena.get(grapheme).unwrap();
                    let width = str.width();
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

                RenderCommand::DeleteLine(n) => {
                    self.out.write_escape(ansi::DeleteLine(n))?;
                }
                RenderCommand::InsertLine(n) => {
                    self.out.write_escape(ansi::InsertLine(n))?;
                }
                RenderCommand::InsertCharacter(n) => {
                    self.reset_background()?;
                    // ICH leaves the cursor in place.
                    self.out.write_escape(ansi::InsertCharacter(n as usize))?;
                }
                RenderCommand::DeleteCharacter(n) => {
                    self.reset_background()?;
                    // DCH leaves the cursor in place.
                    self.out.write_escape(ansi::DeleteCharacter(n as usize))?;
                }
            }
        }

        Ok(())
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

    /// The second — and last — place `Screen` is consulted: addressing.
    ///
    /// A mode switch or an extent change invalidates the whole belief; an
    /// origin change moves only the anchor, which is what makes an inline
    /// band that scrolled cost zero bytes.
    fn reanchor(&mut self, context: &FrameContext) {
        if context.invalidates() {
            self.pen.clear();
        }
        self.anchor = match context.mode() {
            Mode::Fullscreen => Anchor::Absolute,
            Mode::Inline { .. } => Anchor::Relative(context.origin()),
        };
    }

    /// Drops the belief about the terminal. The next move addresses
    /// absolutely and the next span re-states its style.
    pub fn invalidate(&mut self) {
        self.pen.clear();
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
}

impl Encoder<Cursor<Vec<u8>>> {
    pub fn as_bytes(&self) -> &[u8] {
        self.out.get_ref().as_ref()
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(self.as_bytes()).unwrap()
    }

    pub fn take_last(&mut self) -> String {
        let rendered = unsafe { str::from_utf8_unchecked(self.out.get_ref()) }.to_owned();

        self.out.get_mut().clear();
        rendered
    }

    pub fn as_string(&mut self) -> String {
        unsafe { str::from_utf8_unchecked(self.out.get_ref()) }.to_owned()
    }
}

impl<W: Write> Deref for Encoder<W> {
    type Target = W;
    fn deref(&self) -> &Self::Target {
        &self.out
    }
}

impl<W: AsRef<[u8]> + Write> AsRef<[u8]> for Encoder<W> {
    fn as_ref(&self) -> &[u8] {
        self.out.as_ref()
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
    use super::Encoder;
    use crate::Arena;
    use crate::next::{FrameContext, Geometry, Mode, RenderCommand, Scroll};
    use geometry::{Point, Size};
    use std::io::Cursor;
    use utils::Delta;

    fn encoder() -> Encoder<Cursor<Vec<u8>>> {
        Encoder::new(Cursor::new(Vec::new()))
    }

    /// Encodes one frame's worth of commands under `geometry` and returns the bytes.
    fn encode(geometry: Geometry, commands: &[RenderCommand]) -> String {
        let mut encoder = encoder();
        let mut geometry = Delta::from(geometry);
        let mut arena = Arena::new();
        encoder
            .encode(commands, &mut FrameContext::new(&mut geometry, &mut arena))
            .expect("encoding failed");
        encoder.as_string()
    }

    #[test]
    fn a_move_is_absolute_and_row_major() {
        assert_eq!(
            encode(
                Geometry::new(Size::new(80, 24), Mode::Fullscreen),
                &[RenderCommand::Move(Point::new(4, 2))]
            ),
            "\x1b[3;5H",
            "row first, column second, both 1-based"
        );
    }

    #[test]
    fn an_inline_move_is_offset_by_the_region_origin() {
        assert_eq!(
            encode(
                Geometry::new(Size::new(80, 24), Mode::Inline(5)),
                &[RenderCommand::Move(Point::new(0, 1))]
            ),
            "\x1b[2;1H"
        );
    }

    #[test]
    fn a_move_to_where_the_cursor_already_is_emits_nothing() {
        let mut encoder = encoder();
        let mut geometry = Delta::from(Geometry::new(Size::new(80, 24), Mode::Fullscreen));
        let mut arena = Arena::new();
        let commands = [RenderCommand::Move(Point::new(4, 2))];

        encoder
            .encode(&commands, &mut FrameContext::new(&mut geometry, &mut arena))
            .unwrap();
        assert_eq!(encoder.as_str(), "\x1b[3;5H");
        let after_first = encoder.position();

        // Nothing changed, so the change set is empty and the pen belief
        // survives the frame boundary: the same move costs nothing.
        geometry.commit();
        encoder
            .encode(&commands, &mut FrameContext::new(&mut geometry, &mut arena))
            .unwrap();

        assert_eq!(
            encoder.position(),
            after_first,
            "belief survives the frame: {:?}",
            encoder.as_str()
        );
    }

    #[test]
    fn an_extent_change_forgets_the_cursor() {
        let mut encoder = encoder();
        let mut geometry = Delta::from(Geometry::new(Size::new(80, 24), Mode::Fullscreen));
        let mut arena = Arena::new();
        let commands = [RenderCommand::Move(Point::new(4, 2))];

        encoder
            .encode(&commands, &mut FrameContext::new(&mut geometry, &mut arena))
            .unwrap();
        let after_first = encoder.position();

        // The terminal resized: nothing about the old position can be trusted,
        // so the identical move must be re-stated rather than elided.
        geometry.commit();
        geometry.resize(Size::new(80, 2));
        encoder
            .encode(&commands, &mut FrameContext::new(&mut geometry, &mut arena))
            .unwrap();

        assert!(encoder.position() > after_first);
    }

    #[test]
    fn a_scroll_sets_a_region_and_restores_it() {
        // The region is the whole point: without DECSTBM, IL/DL would move
        // every row below the cursor and `bottom` would mean nothing.
        assert_eq!(
            encode(
                Geometry::new(Size::new(80, 24), Mode::Fullscreen),
                &[RenderCommand::Scroll(Scroll {
                    top: 2,
                    bottom: 7,
                    by: 3,
                })]
            ),
            "\x1b[3;8r\x1b[3S\x1b[r"
        );
    }

    #[test]
    fn a_scroll_down_scrolls_down() {
        assert_eq!(
            encode(
                Geometry::new(Size::new(80, 24), Mode::Fullscreen),
                &[RenderCommand::Scroll(Scroll {
                    top: 0,
                    bottom: 3,
                    by: -2,
                })]
            ),
            "\x1b[1;4r\x1b[2T\x1b[r"
        );
    }

    #[test]
    fn a_scroll_forgets_the_cursor() {
        // DECSTBM homes the cursor on some terminals and not others. A `Move`
        // after a scroll must re-address rather than be elided against a pen
        // that was never updated.
        let bytes = encode(
            Geometry::new(Size::new(80, 24), Mode::Fullscreen),
            &[
                RenderCommand::Move(Point::new(0, 0)),
                RenderCommand::Scroll(Scroll {
                    top: 0,
                    bottom: 7,
                    by: 1,
                }),
                RenderCommand::Move(Point::new(0, 0)),
            ],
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
        assert_eq!(
            encode(
                Geometry::new(Size::new(80, 24), Mode::Inline(5)),
                &[RenderCommand::Scroll(Scroll {
                    top: 0,
                    bottom: 4,
                    by: 1,
                })]
            ),
            "\x1b[1;5r\x1b[S\x1b[r"
        );
    }
}
