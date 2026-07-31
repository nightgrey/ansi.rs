use std::io::Write;

use crate::Graphemes;
use ansi::{Capabilities, CursorPosition, SelectGraphicRendition, Style, Write as _};

use super::{Anchor, Change, CursorState, DrawCommand, Geometry, Result, Screen};

/// Turns [`DrawCommand`]s into bytes.
///
/// The encoder is the *terminal state model*: it knows where the cursor is
/// and what the pen is set to, and it knows nothing about what changed. Its
/// belief is separate from [`Geometry`] on purpose — **one is intent, the
/// other is belief, and they are wrong in different ways.**
pub struct Encoder<W: Write> {
    pub out: W,
    pub capabilities: Capabilities,
    cursor: CursorState,
    anchor: Anchor,
}

impl<W: Write> Encoder<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            capabilities: Capabilities::default(),
            cursor: CursorState::default(),
            anchor: Anchor::default(),
        }
    }

    #[must_use]
    pub fn cursor(&self) -> CursorState {
        self.cursor
    }

    #[must_use]
    pub fn anchor(&self) -> Anchor {
        self.anchor
    }

    /// Drops the belief about the terminal. The next move addresses
    /// absolutely and the next span re-states its style.
    pub fn invalidate(&mut self) {
        self.cursor.clear();
    }

    pub fn encode(
        &mut self,
        commands: &[DrawCommand],
        geometry: &Geometry,
        change: Change,
        arena: &Graphemes,
    ) -> Result<()> {
        self.reanchor(geometry, change);

        let width = geometry.size().width;

        for command in commands {
            match *command {
                DrawCommand::Move(to) => {
                    if self.cursor.point == Some(to) {
                        continue;
                    }
                    let at = self.anchor.resolve(to);
                    // `CursorPosition` is row-major: `(y, x)`, not `(x, y)`.
                    self.out.write_escape(CursorPosition(at.y, at.x))?;
                    self.cursor.move_to(to);
                }
                DrawCommand::Style(style) => {
                    if self.cursor.style != style {
                        self.out
                            .write_escape(SelectGraphicRendition::Diff(self.cursor.style, style))?;
                        self.cursor.style = style;
                    }
                }
                DrawCommand::Grapheme { grapheme, width: w } => {
                    self.out.write_all(grapheme.as_str(arena).as_bytes())?;
                    if let Some(point) = self.cursor.point.as_mut() {
                        // `x == width` is the delayed-wrap (phantom) state,
                        // kept in the coordinate rather than a separate flag:
                        // the row stays exact, and the next `Move` compares
                        // unequal and re-addresses.
                        point.x = point.x.saturating_add(w).min(width);
                    }
                }
            }
        }

        Ok(())
    }

    /// The second — and last — place `Screen` is consulted: addressing.
    ///
    /// A mode switch or an extent change invalidates the whole belief; an
    /// origin change moves only the anchor, which is what makes an inline
    /// band that scrolled cost zero bytes.
    fn reanchor(&mut self, geometry: &Geometry, change: Change) {
        if change.invalidates() {
            self.cursor.clear();
        }
        self.anchor = match geometry.mode {
            Screen::Fullscreen => Anchor::Absolute,
            Screen::Inline { .. } => Anchor::Origin(geometry.viewport().origin),
        };
    }

    /// Ends the frame: resets the pen if it is dirty and pushes the bytes out.
    ///
    /// The cursor position deliberately *survives* — that belief is what the
    /// next frame's first `Move` diffs against.
    pub fn flush(&mut self) -> Result<()> {
        if self.cursor.style != Style::None {
            self.out.write_escape(SelectGraphicRendition::Reset)?;
            self.cursor.style = Style::None;
        }
        self.out.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use geometry::{Point, Size};

    use super::*;

    fn encoder() -> Encoder<Vec<u8>> {
        Encoder::new(Vec::new())
    }

    fn bytes(encoder: &Encoder<Vec<u8>>) -> String {
        String::from_utf8(encoder.out.clone()).unwrap()
    }

    #[test]
    fn a_move_is_absolute_and_row_major() {
        let mut encoder = encoder();
        let geometry = Geometry::new(Screen::Fullscreen, Size::new(80, 24));
        encoder
            .encode(
                &[DrawCommand::Move(Point::new(4, 2))],
                &geometry,
                Change::empty(),
                &Graphemes::new(),
            )
            .unwrap();
        // (x=4, y=2) is row 3, column 5 — one-based, row first.
        assert_eq!(bytes(&encoder), "\x1b[3;5H");
    }

    #[test]
    fn an_inline_move_is_offset_by_the_region_origin() {
        let mut encoder = encoder();
        let mut geometry = Geometry::new(Screen::Inline { max_rows: 4 }, Size::new(80, 24));
        geometry.fit(Size::new(80, 2));

        encoder
            .encode(
                &[DrawCommand::Move(Point::new(0, 1))],
                &geometry,
                Change::Extent,
                &Graphemes::new(),
            )
            .unwrap();
        assert_eq!(encoder.anchor(), Anchor::Origin(Point::ZERO));
        assert_eq!(bytes(&encoder), "\x1b[2;1H");
    }

    #[test]
    fn a_move_to_where_the_cursor_already_is_emits_nothing() {
        let mut encoder = encoder();
        let geometry = Geometry::new(Screen::Fullscreen, Size::new(80, 24));
        let arena = Graphemes::new();
        let commands = [DrawCommand::Move(Point::new(4, 2))];

        encoder
            .encode(&commands, &geometry, Change::empty(), &arena)
            .unwrap();
        let after_first = encoder.out.len();
        encoder
            .encode(&commands, &geometry, Change::empty(), &arena)
            .unwrap();
        assert_eq!(encoder.out.len(), after_first, "belief survives the frame");
    }

    #[test]
    fn an_extent_change_forgets_the_cursor() {
        let mut encoder = encoder();
        let geometry = Geometry::new(Screen::Fullscreen, Size::new(80, 24));
        let arena = Graphemes::new();
        let commands = [DrawCommand::Move(Point::new(4, 2))];

        encoder
            .encode(&commands, &geometry, Change::empty(), &arena)
            .unwrap();
        let after_first = encoder.out.len();
        // The terminal resized: nothing about the old position can be trusted.
        encoder
            .encode(&commands, &geometry, Change::Extent, &arena)
            .unwrap();
        assert!(encoder.out.len() > after_first);
    }
}
