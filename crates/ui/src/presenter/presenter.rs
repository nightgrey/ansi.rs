
// ═══════════════════════════════════════════════════════════════════════
// Presenter — frame assembly
// ═══════════════════════════════════════════════════════════════════════

use std::io;
use std::io::{BufWriter, Write};
use ansi::{Mode, Reset, Set, Write as _};
use utils::CountingWriter;
use crate::{Buffer};
use crate::presenter::{detect_scroll,  Command, Commands};
use crate::presenter::encoder::Encoder;

pub struct Presenter<W: Write> {
    writer: CountingWriter<BufWriter<W>>,
    encoder: Encoder,
}

impl<W: Write> Presenter<W> {
    /// First frame diffs against an empty buffer ⇒ full paint. Resize:
    /// recreate the Presenter (or add a `resize()` that rebuilds prev
    /// and invalidates the encoder cursor).
    pub fn new(width: u16, height: u16, writer: W) -> Self {
        Self {
            encoder: Encoder::new(width, height),
            writer: CountingWriter::new(BufWriter::new(writer)),
        }
    }

    pub fn present(
        &mut self,
        prev: &mut Buffer,
        next: &mut Buffer,
    ) -> io::Result<()> {
        self.writer.reset();
        self.writer.write_escape(Set(Mode::SynchronizedOutput))?;

        if let Some(scroll) = detect_scroll(prev, next) {
            self.encoder.encode(Command::Scroll { top: scroll.top, bottom: scroll.bottom, by: scroll.by }, &mut self.writer)?;
            scroll.apply_to(prev);
        }

        for cmd in Commands::from_coalesced_spans(prev, next) {
            self.encoder.encode(cmd, &mut self.writer)?;
        }

        self.writer.write_escape(Reset(Mode::SynchronizedOutput))?;


        std::mem::swap(prev, next);
        Ok(())
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.encoder.resize(width, height); // @TODO: Resize fn
        self.writer.reset();
    }
    
    pub fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }

    pub fn clear(&mut self) {
        self.encoder.clear();
        self.writer.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ansi::{Attribute, Color, SelectGraphicRendition, Style};
    use std::cell::RefCell;
    use std::rc::Rc;
    use crate::Cell;

    const SYNC_ON: &str = "\x1b[?2026h";
    const SYNC_OFF: &str = "\x1b[?2026l";

    /// Shared sink — `present` flushes every frame, so `take()` yields
    /// exactly one frame's bytes while the Presenter stays alive.
    #[derive(Clone, Default)]
    struct Sink(Rc<RefCell<Vec<u8>>>);

    impl Sink {
        fn take(&self) -> String {
            String::from_utf8(std::mem::take(&mut self.0.borrow_mut())).unwrap()
        }
    }

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn row(s: &str) -> Vec<Cell> {
        s.chars().map(|c| Cell::new(c)).collect()
    }

    /// Every frame must be bracketed by the synchronized-output pair;
    /// unwrapping here doubles as that assertion.
    fn payload(frame: &str) -> String {
        frame
            .strip_prefix(SYNC_ON)
            .expect("frame must start with sync-on")
            .strip_suffix(SYNC_OFF)
            .expect("frame must end with sync-off")
            .to_owned()
    }

    #[test]
    fn first_frame_is_a_full_paint() {
        // prev starts blank, so the first frame diffs against emptiness:
        // one CUP to the origin, then the text.
        let sink = Sink::default();
        let mut presenter = Presenter::new(5, 1, sink.clone());
        let mut next = Buffer::from_grid([row("hello")]);
        let mut prev = Buffer::new(next.width, next.height);
        presenter.present(&mut prev, &mut next).unwrap();
        assert_eq!(payload(&sink.take()), "\x1b[1;1Hhello");
    }

    #[test]
    fn identical_frame_emits_nothing() {
        let sink = Sink::default();
        let mut presenter = Presenter::new(5, 1, sink.clone());
        let mut next = Buffer::from_grid([row("hello")]);
        let mut prev = next.clone().cleared();

        presenter.present(&mut prev, &mut next).unwrap();
        sink.take();
        let mut next = Buffer::from_grid([row("hello")]);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        let frame = sink.take();
        assert_eq!(payload(&frame), "", "no-op frame must carry no payload");
        assert_eq!(frame, format!("{SYNC_ON}{SYNC_OFF}"));
    }

    #[test]
    fn single_cell_change_repaints_only_that_cell() {
        let sink = Sink::default();
        let mut presenter = Presenter::new(5, 1, sink.clone());
        let mut next = Buffer::from_grid([row("hello")]);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        sink.take();

        let mut next = Buffer::from_grid([row("hellO")]);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        // Encoder cursor sits one past the 'o' (x=5); a distance-1 move
        // left is a bare backspace.
        assert_eq!(payload(&sink.take()), "\x08O");
    }

    #[test]
    fn present_swaps_next_into_prev() {
        let sink = Sink::default();
        let mut presenter = Presenter::new(2, 1, sink.clone());
        let mut next = Buffer::from_grid([row("hi")]);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();

        // The caller's buffer now holds the old (blank) prev — the
        // allocation-reuse contract.
        assert_eq!(next, Buffer::new(2, 1));

        // And prev must hold the presented frame: repainting the same
        // content is free, restoring the first frame repaints it.
        let mut next = Buffer::from_grid([row("hi")]);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        sink.take();
        let mut next = Buffer::from_grid([row("xy")]);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        assert!(payload(&sink.take()).contains("xy"));
    }

    #[test]
    fn style_change_emits_sgr_before_the_grapheme() {
        let sink = Sink::default();
        let mut presenter = Presenter::new(2, 1, sink.clone());
        let mut next = Buffer::from_grid([row("ab")]);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        sink.take();

        let styled = Style {
            attributes: Attribute::Bold,
            foreground: Color::Red,
            background: Color::None,
        };
        let mut next = Buffer::from_grid([vec![
            Cell::new('a').with_style(styled),
            Cell::new('b'),
        ]]);
        let mut prev = Buffer::new(next.width, next.height);
        presenter.present(&mut prev, &mut next).unwrap();

        // Build the expected transition with the same SGR encoder the
        // pipeline uses — the diff logic itself is oracle-tested elsewhere.
        let mut sgr = Vec::new();
        ansi::Write::write_escape(
            &mut sgr,
            SelectGraphicRendition::Diff(Style::default(), styled),
        )
        .unwrap();
        let sgr = String::from_utf8(sgr).unwrap();

        let payload = payload(&sink.take());
        assert!(
            payload.ends_with(&format!("{sgr}a")),
            "expected …{sgr:?} + 'a', got {payload:?}"
        );
        assert!(!payload.contains('b'), "unchanged cell must not repaint");
    }

    #[test]
    fn scroll_is_encoded_as_region_scroll_plus_residue() {
        let mk = |i: usize| row(&format!("row{i}-"));
        let sink = Sink::default();
        let mut presenter = Presenter::new(5, 8, sink.clone());
        let mut next = Buffer::from_grid((0..8).map(mk));
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        sink.take();

        // next = prev scrolled up by 2, two fresh rows at the bottom
        let mut rows: Vec<Vec<Cell>> = (2..8).map(mk).collect();
        rows.push(row("aaaaa"));
        rows.push(row("bbbbb"));
        let mut next = Buffer::from_grid(rows);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        let payload = payload(&sink.take());

        // DECSTBM over the full region, SU 2, margins reset — one unit.
        assert!(payload.contains("\x1b[1;8r\x1b[2S\x1b[r"), "{payload:?}");
        // Only the exposed rows are repainted; the six surviving rows ride
        // the terminal's scroll.
        assert!(payload.contains("aaaaa") && payload.contains("bbbbb"));
        assert!(!payload.contains("row"), "moved rows must not repaint: {payload:?}");
    }

    #[test]
    fn scroll_resets_background_first() {
        // BCE invariant: exposed lines are erased with the *current*
        // background, so a lingering bg color must be reset before SU.
        let mk = |i: usize| {
            format!("row{i}-")
                .chars()
                .map(|c| Cell::new(c).with_background(Color::Red))
                .collect::<Vec<_>>()
        };
        let sink = Sink::default();
        let mut presenter = Presenter::new(5, 8, sink.clone());
        let mut next = Buffer::from_grid((0..8).map(mk));
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        sink.take();

        let mut rows: Vec<Vec<Cell>> = (2..8).map(mk).collect();
        rows.push(mk(8));
        rows.push(mk(9));
        let mut next = Buffer::from_grid(rows);
        let mut prev = next.clone().cleared();
        presenter.present(&mut prev, &mut next).unwrap();
        let payload = payload(&sink.take());

        assert!(
            payload.contains("\x1b[49m\x1b[1;8r"),
            "bg reset must immediately precede the scroll: {payload:?}"
        );
    }

    #[test]
    fn writer_errors_propagate() {
        struct FailingWriter;
        impl Write for FailingWriter {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("boom"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::other("boom"))
            }
        }

        let mut presenter = Presenter::new(3, 1, FailingWriter);
        let mut next = Buffer::from_grid([row("abc")]);
        let mut prev = next.clone().cleared();
        let result = presenter.present(&mut prev, &mut next);
        assert!(result.is_err());
    }
}
