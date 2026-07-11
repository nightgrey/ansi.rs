use crate::presenter::encoder::Encoder;
use crate::presenter::{Command, Commands, scroll_detection};
use crate::{Buffer, Cell, Graphemes, ScrollDetection};
use ansi::{Mode, Reset, Set, Write as _};
use std::io;
use std::io::{BufWriter, Write};
use utils::CountingWriter;

pub struct Presenter<W: Write> {
    writer: CountingWriter<BufWriter<W>>,
    encoder: Encoder,
}

impl<W: Write> Presenter<W> {
    /// The first `present` diffs against whatever `prev` the caller hands
    /// in — an empty buffer ⇒ full paint.
    pub fn new(width: u16, height: u16, writer: W) -> Self {
        Self {
            encoder: Encoder::new(width, height),
            writer: CountingWriter::new(BufWriter::new(writer)),
        }
    }

    /// Writes one complete frame: the diff that turns `prev` into `next`,
    /// bracketed by synchronized-output and flushed to the terminal.
    ///
    /// `prev` is the caller's model of the screen; a detected scroll is
    /// applied to it so the ordinary diff produces the residue. `next` is
    /// left untouched — the caller keeps both buffers and swaps them.
    pub fn present(
        &mut self,
        prev: &mut Buffer,
        next: &Buffer,
        arena: &Graphemes,
    ) -> io::Result<()> {
        self.writer.reset();
        self.writer.write_escape(Set(Mode::SynchronizedOutput))?;

        if let Some(scroll) = ScrollDetection(prev, next).is_some() {
            self.encoder
                .encode(Command::Scroll(scroll), arena, &mut self.writer)?;
            
            scroll.transform(prev);
        }

        for command in Commands::from_coalesced_spans(prev, next) {
            self.encoder.encode(command, arena, &mut self.writer)?;
        }

        self.writer.write_escape(Reset(Mode::SynchronizedOutput))?;
        self.writer.flush()
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.encoder.resize(width, height);
    }

    /// Forgets all tracked terminal state (cursor, SGR); the next frame
    /// re-establishes it explicitly.
    pub fn clear(&mut self) {
        self.encoder.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cell, Graphemes};
    use ansi::styled::Styled;
    use ansi::{Attribute, Color, SelectGraphicRendition, Style};
    use std::cell::RefCell;
    use std::rc::Rc;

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

    /// The caller's side of the contract, exactly as the Runtime does it:
    /// keep a front (screen) and back (next frame) buffer, present, swap.
    struct Rig {
        presenter: Presenter<Sink>,
        sink: Sink,
        front: Buffer,
        back: Buffer,
        arena: Graphemes,
    }

    impl Rig {
        fn new(width: u16, height: u16) -> Self {
            let sink = Sink::default();
            Self {
                presenter: Presenter::new(width, height, sink.clone()),
                sink,
                front: Buffer::new(width, height),
                back: Buffer::new(width, height),
                arena: Graphemes::new(),
            }
        }

        /// Presents `next` as the new frame and returns its bytes.
        fn frame(&mut self, next: Buffer) -> String {
            self.back = next;
            self.presenter
                .present(&mut self.front, &self.back, &self.arena)
                .unwrap();
            std::mem::swap(&mut self.front, &mut self.back);
            self.sink.take()
        }
    }

    #[test]
    fn first_frame_is_a_full_paint() {
        // The front starts blank, so the first frame diffs against
        // emptiness: one CUP to the origin, then the text.
        let mut rig = Rig::new(5, 1);
        let frame = rig.frame(Buffer::from_grid([row("hello")]));
        assert_eq!(payload(&frame), "\x1b[1;1Hhello");
    }

    #[test]
    fn identical_frame_emits_nothing() {
        let mut rig = Rig::new(5, 1);
        rig.frame(Buffer::from_grid([row("hello")]));
        let frame = rig.frame(Buffer::from_grid([row("hello")]));
        assert_eq!(payload(&frame), "", "no-op frame must carry no payload");
        assert_eq!(frame, format!("{SYNC_ON}{SYNC_OFF}"));
    }

    #[test]
    fn single_cell_change_repaints_only_that_cell() {
        let mut rig = Rig::new(5, 1);
        rig.frame(Buffer::from_grid([row("hello")]));
        // Printing through the last column forgot the cursor (delayed-wrap
        // insurance), so the move is a full CUP — but only 'O' repaints.
        let frame = rig.frame(Buffer::from_grid([row("hellO")]));
        assert_eq!(payload(&frame), "\x1b[1;5HO");
    }

    #[test]
    fn distance_one_left_is_a_bare_backspace() {
        // Room on the right keeps the cursor known after "hi" (x=2);
        // changing x=1 is then a single BS instead of any CSI move.
        let mut rig = Rig::new(4, 1);
        rig.frame(Buffer::from_grid([vec![
            Cell::new('h'),
            Cell::new('i'),
            Cell::EMPTY,
            Cell::EMPTY,
        ]]));
        let frame = rig.frame(Buffer::from_grid([vec![
            Cell::new('h'),
            Cell::new('X'),
            Cell::EMPTY,
            Cell::EMPTY,
        ]]));
        assert_eq!(payload(&frame), "\x08X");
    }

    #[test]
    fn present_leaves_next_untouched() {
        let sink = Sink::default();
        let mut presenter = Presenter::new(2, 1, sink.clone());
        let arena = Graphemes::new();
        let next = Buffer::from_grid([row("hi")]);
        let reference = next.clone();
        let mut prev = Buffer::new(2, 1);
        presenter.present(&mut prev, &next, &arena).unwrap();
        assert_eq!(next, reference, "next is the caller's buffer to keep");
    }

    #[test]
    fn prev_tracks_the_screen_across_frames() {
        let mut rig = Rig::new(2, 1);
        rig.frame(Buffer::from_grid([row("hi")]));
        let frame = rig.frame(Buffer::from_grid([row("xy")]));
        assert!(payload(&frame).contains("xy"));
        // Going back repaints — the diff runs against the real screen
        // content, not against the frame before last.
        let frame = rig.frame(Buffer::from_grid([row("hi")]));
        assert!(payload(&frame).contains("hi"));
    }

    #[test]
    fn style_change_emits_sgr_before_the_grapheme() {
        let mut rig = Rig::new(2, 1);
        rig.frame(Buffer::from_grid([row("ab")]));

        let styled = Style {
            attributes: Attribute::Bold,
            foreground: Color::Red,
            background: Color::None,
        };
        let frame = rig.frame(Buffer::from_grid([vec![
            Cell::new('a').replaced(styled),
            Cell::new('b'),
        ]]));

        // Build the expected transition with the same SGR encoder the
        // pipeline uses — the diff logic itself is oracle-tested elsewhere.
        let mut sgr = Vec::new();
        ansi::Write::write_escape(
            &mut sgr,
            SelectGraphicRendition::Diff(Style::default(), styled),
        )
        .unwrap();
        let sgr = String::from_utf8(sgr).unwrap();

        let payload = payload(&frame);
        assert!(
            payload.ends_with(&format!("{sgr}a")),
            "expected …{sgr:?} + 'a', got {payload:?}"
        );
        assert!(!payload.contains('b'), "unchanged cell must not repaint");
    }

    #[test]
    fn scroll_is_encoded_as_region_scroll_plus_residue() {
        let mk = |i: usize| row(&format!("row{i}-"));
        let mut rig = Rig::new(5, 8);
        rig.frame(Buffer::from_grid((0..8).map(mk)));

        // next = prev scrolled up by 2, two fresh rows at the bottom
        let mut rows: Vec<Vec<Cell>> = (2..8).map(mk).collect();
        rows.push(row("aaaaa"));
        rows.push(row("bbbbb"));
        let payload = payload(&rig.frame(Buffer::from_grid(rows)));

        // DECSTBM over the full region, SU 2, margins reset — one unit.
        assert!(payload.contains("\x1b[1;8r\x1b[2S\x1b[r"), "{payload:?}");
        // Only the exposed rows are repainted; the six surviving rows ride
        // the terminal's scroll.
        assert!(payload.contains("aaaaa") && payload.contains("bbbbb"));
        assert!(
            !payload.contains("row"),
            "moved rows must not repaint: {payload:?}"
        );
    }

    #[test]
    fn scroll_resets_background_first() {
        // BCE invariant: exposed lines are erased with the *current*
        // background, so a lingering bg color must be reset before SU.
        let mk = |i: usize| {
            format!("row{i}-")
                .chars()
                .map(|c| Cell::new(c).background(Color::Red))
                .collect::<Vec<_>>()
        };
        let mut rig = Rig::new(5, 8);
        rig.frame(Buffer::from_grid((0..8).map(mk)));

        let mut rows: Vec<Vec<Cell>> = (2..8).map(mk).collect();
        rows.push(mk(8));
        rows.push(mk(9));
        let payload = payload(&rig.frame(Buffer::from_grid(rows)));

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
        let arena = Graphemes::new();
        let next = Buffer::from_grid([row("abc")]);
        let mut prev = Buffer::new(3, 1);
        assert!(presenter.present(&mut prev, &next, &arena).is_err());
    }
}
