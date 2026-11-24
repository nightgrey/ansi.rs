use super::spans::Spans;
use crate::Buffer;
use crate::{RenderCommand, ScrollDetection};
use ansi::{Capabilities, Style, Styled};
use geometry::Point;
use smallvec::SmallVec;

/// Diffs two buffers into a list of [`RenderCommand`]s.
///
/// The presenter is the middle stage of the pipeline: it takes the screen
/// model (`front`) and the composed frame (`back`), detects scrolling, and
/// emits the minimal command list that turns one into the other. It never
/// writes bytes — that is the encoder's job.
#[derive(Debug)]
pub struct Presenter {
    /// The command list built by the last [`present`](Self::present) call.
    commands: Vec<RenderCommand>,
    /// The scroll detector, stateless between frames.
    scroll_detection: ScrollDetection,
    /// What the terminal can do — defaults to the static `$TERM` tier.
    /// A scroll the terminal can't perform is skipped entirely (the cell
    /// diff repaints instead); the detection result is dropped *with* the
    /// command, because applying it to `front` while the screen didn't
    /// move would desync the model.
    capabilities: Capabilities,
}

impl Presenter {
    /// A presenter with the default capability set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capabilities(mut self, capabilities: Capabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    pub fn set_capabilities(&mut self, capabilities: Capabilities) {
        self.capabilities = capabilities;
    }

    /// Produces the commands that turn `front` (what the terminal shows) into
    /// `back` (the frame just composed).
    ///
    /// `front` is the caller's *model of the screen*, and a detected scroll is
    /// applied to it: the terminal is about to move those rows, so the model has
    /// to move with them or the diff below repaints everything the scroll
    /// already handled — which made a detected scroll pure added cost. `back` is
    /// read-only; the caller owns both buffers and swaps them once the frame has
    /// reached the terminal.
    pub fn present(&mut self, front: &mut Buffer, back: &Buffer) -> &[RenderCommand] {
        self.commands.clear();

        // Detection reads the pre-scroll front, so the borrow has to end before
        // anything moves — `Scrolls` is a `Drain`, so collect rather than hold
        // it across the mutation.
        for scroll in self
            .scroll_detection
            .run(front, back, Spans::new(front, back).coalescing())
        {
            if scroll.is_supported(self.capabilities) {
                front.scroll(scroll.top, scroll.bottom, scroll.by);
                self.commands.push(RenderCommand::Scroll(scroll));
            }
        }

        // Re-derived deliberately: `Spans` is `Copy` and captures `&Buffer`, so
        // spans taken before the scroll describe a screen that no longer exists.
        for span in Spans::new(front, back).coalescing() {
            let y = span.y;
            let next = unsafe { back.row_unchecked(y) };
            // A shorter front means those rows have never been drawn
            let previous: &[_] = if y < front.height() {
                unsafe { front.row_unchecked(y) }
            } else {
                &[]
            };

            // The span gives us the exact range that changed
            let mut x = span.x.start as usize;
            let end = span.x.end as usize;
            while x < end {
                if previous.get(x) == Some(&next[x]) {
                    x += 1;
                    continue;
                }

                // A run of differing cells within the span
                let mut start = x;
                while start > 0 && next[start].is_continuation() {
                    start -= 1;
                }

                // Find the end of this run within the span
                let end = end.min(next.len());
                while x < end && previous.get(x) != Some(&next[x]) {
                    x += 1;
                }

                self.commands
                    .push(RenderCommand::Move(Point::new(start as u16, y)));

                let mut style: Option<Style> = None;

                for cell in &next[start..x] {
                    if cell.is_continuation() {
                        continue;
                    }
                    if style != Some(cell.style()) {
                        style = Some(cell.style());
                        self.commands.push(RenderCommand::Style(cell.style()));
                    }
                    self.commands.push(RenderCommand::Glyph(cell.grapheme));
                }
            }
        }

        &self.commands
    }
}

impl Default for Presenter {
    fn default() -> Self {
        Self {
            commands: Vec::new(),
            scroll_detection: ScrollDetection::default(),
            capabilities: Capabilities::env(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cell, GraphemeSources};
    use crate::Scroll;

    fn buffer(width: u16, height: u16, rows: &[(u16, u16, &str)]) -> Buffer {
        let mut buffer = Buffer::new(width, height);
        for &(x, y, text) in rows {
            for (offset, ch) in text.chars().enumerate() {
                buffer[(x + offset as u16, y)] = Cell::from(ch);
            }
        }
        buffer
    }

    #[test]
    fn scroll_detection() {
        let mut front = Buffer::from_rows(
            80,
            80,
            [
                "one", "two", "three", "four", "five", "six", "seven", "eight",
            ],
        );
        let back = Buffer::from_rows(
            80,
            80,
            [
                "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            ],
        );

        let mut presenter = Presenter::new();
        presenter.capabilities = Capabilities::All;

        assert_eq!(
            presenter
                .present(&mut front, &back)
                .iter()
                .find(|op| matches!(op, RenderCommand::Scroll(_))),
            Some(&RenderCommand::Scroll(Scroll {
                top: 0,
                bottom: 7,
                by: 2
            }))
        );
    }

    #[test]
    fn an_unchanged_frame_emits_nothing() {
        let mut front = buffer(10, 2, &[(0, 0, "hi")]);
        let back = front.clone();
        assert!(Presenter::new().present(&mut front, &back).is_empty());
    }

    #[test]
    fn only_the_differing_span_is_emitted() {
        let mut front = buffer(10, 2, &[(0, 0, "hello")]);
        let back = buffer(10, 2, &[(0, 0, "heXXo")]);

        let mut presenter = Presenter::new();
        let commands = presenter.present(&mut front, &back);

        assert_eq!(commands[0], RenderCommand::Move(Point::new(2, 0)));
        let graphemes: Vec<_> = commands
            .iter()
            .filter_map(|c| match c {
                RenderCommand::Glyph(grapheme, ..) => Some(*grapheme),
                _ => None,
            })
            .collect();
        assert_eq!(graphemes.len(), 2, "the two changed cells, nothing else");
    }

    #[test]
    fn a_style_is_emitted_once_per_run_that_uses_it() {
        let mut front = Buffer::new(4, 1);
        let mut back = Buffer::new(4, 1);
        let mut styled = Cell::from('x').cloned_from(Style::Bold);
        back[(0u16, 0u16)] = styled;
        back[(1u16, 0u16)] = styled;
        back[(2u16, 0u16)] = Cell::from('y');

        let mut presenter = Presenter::new();
        let styles = presenter
            .present(&mut front, &back)
            .iter()
            .filter(|c| matches!(c, RenderCommand::Style(_)))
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
        back[(1u16, 0u16)] = Cell::from('世');
        back[(2u16, 0u16)] = Cell::CONTINUATION;
        let mut front = back.clone();
        front[(2u16, 0u16)] = Cell::from('x');

        let mut presenter = Presenter::new();
        let commands = presenter.present(&mut front, &back);
        assert_eq!(
            commands[0],
            RenderCommand::Move(Point::new(1, 0)),
            "nudged left off the continuation onto the head"
        );
        assert!(
            matches!(commands.last(), Some(RenderCommand::Glyph(_))),
            "{commands:?}"
        );
    }

    #[test]
    fn a_taller_back_buffer_draws_the_rows_the_front_never_had() {
        let mut back = Buffer::new(4, 3);
        back[(0, 2)] = Cell::from('a');
        back[(1, 2)] = Cell::from('b');
        back[(2, 2)] = Cell::from('c');
        let mut front = back.clone();
        front.clear();

        let mut presenter = Presenter::new();
        let commands = presenter.present(&mut front, &back);

        assert!(commands.contains(&RenderCommand::Move(Point::new(0, 2))));
    }

    #[test]
    fn a_scroll_is_skipped_when_the_terminal_lacks_su_or_sd() {
        // linux console has no SU/SD: the detected scroll must not be
        // emitted — and must not be applied to `front`, or the model
        // moves while the screen doesn't.
        let mut front = Buffer::from_rows(
            80,
            80,
            [
                "one", "two", "three", "four", "five", "six", "seven", "eight",
            ],
        );
        let back = Buffer::from_rows(
            80,
            80,
            [
                "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            ],
        );
        let before = front.clone();

        let mut presenter = Presenter::new();
        presenter.capabilities = Capabilities::All;
        presenter.capabilities.remove(Capabilities::SU);
        let commands = presenter.present(&mut front, &back);

        assert!(
            !commands
                .iter()
                .any(|c| matches!(c, RenderCommand::Scroll(_))),
            "no scroll may be emitted without SU"
        );
        assert_eq!(front, before, "the model must not move either");
    }

    #[test]
    fn a_scroll_leaves_only_the_exposed_rows_to_the_diff() {
        // The point of detecting a scroll. `present` applies it to `front`, so
        // the rows the terminal will move are already in place when the cell
        // diff runs and only the newly exposed ones are repainted. Without the
        // apply, the scroll was emitted *and* every moved row repainted after
        // it — strictly more bytes than not detecting it at all.
        let mut front = Buffer::from_rows(
            80,
            80,
            [
                "one", "two", "three", "four", "five", "six", "seven", "eight",
            ],
        );
        let back = Buffer::from_rows(
            80,
            80,
            [
                "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            ],
        );

        let mut presenter = Presenter::new();
        presenter.capabilities = Capabilities::All;
        let commands = presenter.present(&mut front, &back);

        assert!(
            commands
                .iter()
                .any(|c| matches!(c, RenderCommand::Scroll(_))),
            "the shift must be detected"
        );

        let rows: Vec<u16> = commands
            .iter()
            .filter_map(|c| match c {
                RenderCommand::Move(point) => Some(point.y),
                _ => None,
            })
            .collect();
        assert!(
            rows.iter().all(|&y| y >= 6),
            "only rows 6 and 7 are exposed by a 2-row scroll; got {rows:?}"
        );
        assert!(
            !rows.is_empty(),
            "the exposed rows still have to be painted"
        );
    }
}
