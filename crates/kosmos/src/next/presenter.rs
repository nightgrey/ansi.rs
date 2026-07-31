use ansi::{Style, Styled};
use geometry::Point;

use crate::{Buffer, Grapheme};

/// What the presenter asks the terminal to do.
///
/// Deliberately *semantic*: no escape sequence appears here, and no notion of
/// what changed survives past here. That is the whole contract between the
/// two stages —
///
/// > **Presenter minimizes cells. Encoder minimizes bytes.**
///
/// The presenter emits the style of every span it starts; the encoder tracks
/// the pen and drops the ones that are already in effect. Neither needs the
/// other's optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawCommand {
    /// Move to a **viewport-local** point. Translating to a screen address is
    /// the encoder's business (see [`Anchor`](super::Anchor)).
    Move(Point),
    Style(Style),
    Grapheme {
        grapheme: Grapheme,
        width: u16,
    },
}

/// Diffs the screen model against the new frame.
///
/// Stateless apart from the command scratch — the front buffer it diffs
/// against is owned by the renderer, and the terminal state it knows nothing
/// about is owned by the encoder.
#[derive(Debug, Default)]
pub struct Presenter {
    commands: Vec<DrawCommand>,
}

impl Presenter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Produces the commands that turn `front` (what the terminal shows) into
    /// `back` (the frame just composed).
    ///
    /// Both buffers are read-only: the caller owns them and swaps after the
    /// frame reaches the terminal.
    pub fn present(&mut self, front: &Buffer, back: &Buffer) -> &[DrawCommand] {
        self.commands.clear();

        for y in 0..back.height() {
            let next = back.get_row(y);
            // A shorter front means those rows have never been drawn: an
            // empty slice makes every cell differ, which is correct.
            let previous: &[_] = if y < front.height() {
                front.get_row(y)
            } else {
                &[]
            };

            if previous == next {
                continue;
            }

            let mut x = 0;
            while x < next.len() {
                if previous.get(x) == Some(&next[x]) {
                    x += 1;
                    continue;
                }

                // A run of differing cells. Nudge the start left off a
                // continuation cell: printing the wide grapheme's head is what
                // fills its continuation, so a run may not begin on one.
                let mut start = x;
                while start > 0 && next[start].is_continuation() {
                    start -= 1;
                }
                while x < next.len() && previous.get(x) != Some(&next[x]) {
                    x += 1;
                }

                self.emit(&next[start..x], Point::new(start as u16, y));
            }
        }

        &self.commands
    }

    fn emit(&mut self, span: &[crate::Cell], at: Point) {
        self.commands.push(DrawCommand::Move(at));

        // Unknown, not `Style::default()`: the first style of every span is
        // emitted and the *encoder* elides it if the pen already matches.
        // Starting from a default here means a span of unstyled cells emits
        // nothing while the pen still carries the previous frame's SGR.
        let mut style: Option<Style> = None;

        for cell in span {
            // Continuation cells carry no grapheme — the head printed them.
            if cell.is_continuation() {
                continue;
            }
            if style != Some(cell.style()) {
                style = Some(cell.style());
                self.commands.push(DrawCommand::Style(cell.style()));
            }
            self.commands.push(DrawCommand::Grapheme {
                grapheme: cell.grapheme(),
                width: cell.display_width() as u16,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cell;

    fn buffer(width: u16, height: u16, rows: &[(u16, u16, &str)]) -> Buffer {
        let mut buffer = Buffer::new(width, height);
        for &(x, y, text) in rows {
            for (offset, ch) in text.chars().enumerate() {
                buffer[(x + offset as u16, y)] = Cell::new(ch);
            }
        }
        buffer
    }

    #[test]
    fn an_unchanged_frame_emits_nothing() {
        let front = buffer(10, 2, &[(0, 0, "hi")]);
        let back = front.clone();
        assert!(Presenter::new().present(&front, &back).is_empty());
    }

    #[test]
    fn only_the_differing_span_is_emitted() {
        let front = buffer(10, 2, &[(0, 0, "hello")]);
        let back = buffer(10, 2, &[(0, 0, "heXXo")]);

        let mut presenter = Presenter::new();
        let commands = presenter.present(&front, &back);

        assert_eq!(commands[0], DrawCommand::Move(Point::new(2, 0)));
        let graphemes: Vec<_> = commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Grapheme { grapheme, .. } => Some(*grapheme),
                _ => None,
            })
            .collect();
        assert_eq!(graphemes.len(), 2, "the two changed cells, nothing else");
    }

    #[test]
    fn a_style_is_emitted_once_per_run_that_uses_it() {
        let front = Buffer::new(4, 1);
        let mut back = Buffer::new(4, 1);
        let mut styled = Cell::new('x');
        *styled.style_mut() = Style::default().bold();
        back[(0u16, 0u16)] = styled;
        back[(1u16, 0u16)] = styled;
        back[(2u16, 0u16)] = Cell::new('y');

        let mut presenter = Presenter::new();
        let styles = presenter
            .present(&front, &back)
            .iter()
            .filter(|c| matches!(c, DrawCommand::Style(_)))
            .count();
        assert_eq!(styles, 2, "one per style change, not per cell");
    }

    #[test]
    fn a_run_never_starts_on_a_continuation_cell() {
        // A wide grapheme occupies two cells. When only the *continuation*
        // differs, the run must still start at the head — the head is what
        // prints both cells, so a run beginning on the continuation would
        // emit nothing for that column pair.
        let mut back = Buffer::new(4, 1);
        back[(1u16, 0u16)] = Cell::new('世');
        back[(2u16, 0u16)] = Cell::CONTINUATION;
        let mut front = back.clone();
        front[(2u16, 0u16)] = Cell::new('x');

        let mut presenter = Presenter::new();
        let commands = presenter.present(&front, &back);
        assert_eq!(
            commands[0],
            DrawCommand::Move(Point::new(1, 0)),
            "nudged left off the continuation onto the head"
        );
        assert!(
            matches!(
                commands.last(),
                Some(DrawCommand::Grapheme { width: 2, .. })
            ),
            "{commands:?}"
        );
    }

    #[test]
    fn a_taller_back_buffer_draws_the_rows_the_front_never_had() {
        let front = Buffer::new(4, 1);
        let back = buffer(4, 3, &[(0, 2, "ab")]);

        let mut presenter = Presenter::new();
        let commands = presenter.present(&front, &back);
        assert!(commands.contains(&DrawCommand::Move(Point::new(0, 2))));
    }
}
