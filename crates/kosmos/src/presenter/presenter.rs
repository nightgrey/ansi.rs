use crate::presenter::encoder::{Encoder, EncoderOptions};
use crate::presenter::{Command, Commands};
use crate::{Buffer, Cell, Graphemes, Scroll, ScrollDetection};
use ansi::{
    Capabilities, CostModel, DeleteCharacter, EraseLineToEnd, EraseLineToStart, InsertCharacter,
    Mode, ResetMode, SetMode, Write as _,
};
use std::io;
use std::io::{BufWriter, Write};
use unicode_segmentation::UnicodeSegmentation;
use utils::CountingWriter;

pub struct Presenter<W: Write> {
    writer: CountingWriter<BufWriter<W>>,
    encoder: Encoder,
    /// Lines queued to scroll into the history *above* an inline session's
    /// rows; flushed at the start of the next frame (the reference's
    /// `queueAbove`). Only ever fills without the alt screen, which has no
    /// "above" to write into.
    queue_above: Vec<String>,
    /// A terminal resize invalidated the screen under us: the next frame
    /// opens with Move-to-origin + ED (the reference's `clearUpdate` /
    /// `clearBelow(blank, 0)`) so it repaints onto a blank slate.
    pending_clear: bool,
}

impl<W: Write> Presenter<W> {
    /// The first `present` diffs against whatever `prev` the caller hands
    /// in — an empty buffer ⇒ full paint.
    pub fn new(width: u16, height: u16, writer: W) -> Self {
        Self {
            encoder: Encoder::new(width, height),
            writer: CountingWriter::new(BufWriter::new(writer)),
            queue_above: Vec::new(),
            pending_clear: false,
        }
    }

    pub fn with_options(mut self, options: EncoderOptions) -> Self {
        self.encoder = self.encoder.with_options(options);
        self
    }

    /// Ends inline output: parks the cursor on a fresh line below the
    /// content and flushes, so whatever follows (the shell prompt) starts
    /// under the UI instead of over it — the reference's `Close`.
    pub fn finish(&mut self, arena: &Graphemes) -> io::Result<()> {
        self.encoder.finish(arena, &mut self.writer)?;
        self.writer.flush()
    }

    /// Queues `text` to be written above the session's rows on the next
    /// frame — scrollback history, not managed by any buffer (the
    /// reference's `InsertAbove`). Multi-line text queues one entry per
    /// `\n`-separated line; each line is truncated to the screen width so
    /// it occupies exactly one row (cell-measured — escape sequences are
    /// *not* yet skipped, so styled history will truncate early for now).
    /// A no-op under the alt screen, which has no above.
    pub fn insert_above(&mut self, text: &str) {
        if self.encoder.options().alt_screen {
            return;
        }
        let width = usize::from(self.encoder.width());
        for line in text.split('\n') {
            self.queue_above.push(truncate(line, width));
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
        self.writer
            .write_escape(SetMode(Mode::SynchronizedOutput))?;

        // Queued history rides in front of the frame; the dance leaves the
        // screen content where it was, so `prev` stays valid and the diff
        // below is undisturbed.
        if !self.queue_above.is_empty() {
            self.encoder
                .insert_above(&self.queue_above, arena, &mut self.writer)?;
            self.queue_above.clear();
        }

        // A resize left unknown content on screen (a reflowing terminal
        // rewraps our old rows): erase from the origin down and blank
        // `prev` to match, so the frame repaints everything onto a blank
        // slate — the reference's `clearUpdate`. The first move opens with
        // CR (the pen column was parked at `width` by the resize), which
        // re-establishes the column absolutely; the row stays best-effort.
        if self.pending_clear {
            self.pending_clear = false;
            self.encoder
                .encode(Command::Move { x: 0, y: 0 }, arena, &mut self.writer)?;
            self.encoder
                .encode(Command::EraseDisplayToEnd, arena, &mut self.writer)?;
            prev[0usize..].fill(Cell::EMPTY);
        }

        // DECSTBM addresses absolute screen rows — meaningless when the
        // session's rows are relative (inline); those frames repaint
        // through the ordinary diff instead.
        if !self.encoder.options().relative_cursor
            && let Some(scroll) = ScrollDetection(prev, next).is_some()
        {
            self.encoder.encode(
                Command::Scroll {
                    top: scroll.top,
                    bottom: scroll.bottom,
                    by: scroll.by,
                },
                arena,
                &mut self.writer,
            )?;

            Self::scroll(scroll, prev);
        }

        if let Some(top) = clear_bottom(prev, next) {
            self.encoder
                .encode(Command::Move { x: 0, y: top }, arena, &mut self.writer)?;
            self.encoder
                .encode(Command::EraseDisplayToEnd, arena, &mut self.writer)?;
            // Model the terminal, like `ScrollCommand::transform`: with the
            // rows blanked in `prev`, the ordinary diff skips them.
            let width = prev.width as usize;
            prev[top as usize * width..].fill(Cell::EMPTY);
        }

        // Per-row alignment pre-pass, from cellbuf's `transformLine`: grown
        // leading blanks erase with one EL 1; a shifted row realigns with
        // one ICH/DCH so the span diff repaints only the shift residue.
        // Like the passes above, each hit rewrites `prev` to model the
        // terminal. The commands are imperative by then, so ICH/DCH are
        // capability-gated *here*, not in the encoder.
        let caps = self.encoder.capabilities();
        let width = prev.width as usize;
        for y in 0..next.height() {
            let start = y as usize * width;
            // Untouched rows need no realignment; equality is memcmp-speed
            // while detect_shift's anchor walk is not.
            if prev.get_row(y) == next.get_row(y) {
                continue;
            }
            if let Some(n) = clear_leading(prev.get_row(y), next.get_row(y)) {
                self.encoder
                    .encode(Command::Move { x: n - 1, y }, arena, &mut self.writer)?;
                self.encoder
                    .encode(Command::EraseLineToStart, arena, &mut self.writer)?;
                prev[start..start + usize::from(n)].fill(Cell::EMPTY);
            }
            match detect_shift(prev.get_row(y), next.get_row(y), caps) {
                Some(Shift::Insert { at, n }) => {
                    self.encoder
                        .encode(Command::Move { x: at, y }, arena, &mut self.writer)?;
                    self.encoder
                        .encode(Command::InsertCharacter(n), arena, &mut self.writer)?;
                    let row = &mut prev[start + usize::from(at)..start + width];
                    row.rotate_right(usize::from(n));
                    row[..usize::from(n)].fill(Cell::EMPTY);
                }
                Some(Shift::Delete { at, n }) => {
                    self.encoder
                        .encode(Command::Move { x: at, y }, arena, &mut self.writer)?;
                    self.encoder
                        .encode(Command::DeleteCharacter(n), arena, &mut self.writer)?;
                    let row = &mut prev[start + usize::from(at)..start + width];
                    row.rotate_left(usize::from(n));
                    let len = row.len();
                    row[len - usize::from(n)..].fill(Cell::EMPTY);
                }
                None => {}
            }
        }

        for command in Commands::from_coalesced_spans(prev, next) {
            self.encoder.encode(command, arena, &mut self.writer)?;
        }

        // Inline frames end with the cursor parked at the region origin.
        // Column 0 of row 0 is the one position a terminal-side reflow can
        // never move relative to our content: rewrapping a line only grows
        // continuation rows *below* its start, while a cursor left mid-row
        // (where the last dirty span happened to end) gets dragged along
        // with the rewrapped text. Parked here, the pen still matches the
        // physical cursor when a width resize rewraps the region under us,
        // so the resize repaint anchors exactly — leaving the cursor at the
        // frame's last span instead abandoned the header's first wrapped
        // fragment above the re-anchor on every shrink step (caught by the
        // reflow-terminal harness). Costs a few bytes per frame; the real
        // cursor is expected hidden while a session renders.
        if self.encoder.options().relative_cursor {
            self.encoder
                .encode(Command::Move { x: 0, y: 0 }, arena, &mut self.writer)?;
        }

        self.writer
            .write_escape(ResetMode(Mode::SynchronizedOutput))?;
        self.writer.flush()
    }

    pub fn scroll(by: Scroll, buffer: &mut Buffer) {
        let w = buffer.width as usize;
        let (top, bottom) = (by.top as usize, by.bottom as usize);
        let region = &mut buffer[top * w..(bottom + 1) * w];
        let k = by.by.unsigned_abs() as usize * w;
        if by.by > 0 {
            region.rotate_left(k);
            let n = region.len();
            region[n - k..].fill(Cell::default());
        } else {
            region.rotate_right(k);
            region[..k].fill(Cell::default());
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.encoder.resize(width, height);
    }

    /// Terminal resize for a relative-cursor (inline) presenter: the pen is
    /// the only anchor to the region origin, so it survives — see
    /// [`Encoder::resize_inline`]. Also schedules the reference's
    /// `clearUpdate` for the next frame: move to the region origin and
    /// erase below it, so the repaint starts from a blank slate. Without
    /// it, cells the new frame leaves blank keep showing whatever the
    /// resize reflowed into them — the diff never touches a blank-to-blank
    /// cell, and after a width change the screen under us is anything but
    /// blank.
    pub fn resize_inline(&mut self, width: u16, height: u16) {
        self.encoder.resize_inline(width, height);
        self.pending_clear = true;
    }

    /// Fits the screen model to a new inline content height. Gentle,
    /// unlike [`resize`](Self::resize): the *terminal* didn't change — our
    /// region did — so the pen and the encoder's created-rows bookkeeping
    /// survive. Shrinking first erases the abandoned rows (the reference's
    /// `partialClear`): everything below an inline session's content is
    /// its own, and blank is what the model assumes. The bytes ride the
    /// buffered writer into the next frame's flush.
    pub fn resize_height(&mut self, height: u16, arena: &Graphemes) -> io::Result<()> {
        if height < self.encoder.height() {
            // Park on the first abandoned row (legal under the old
            // height) and erase to the end of the display.
            self.encoder
                .encode(Command::Move { x: 0, y: height }, arena, &mut self.writer)?;
            self.encoder
                .encode(Command::EraseDisplayToEnd, arena, &mut self.writer)?;
        }
        self.encoder.resize_height(height);
        Ok(())
    }
    /// Forgets all tracked terminal state (cursor, SGR); the next frame
    /// re-establishes it explicitly.
    pub fn clear(&mut self) {
        self.encoder.clear();
    }
}

/// The prefix of `line` that fits `width` terminal cells, cut at a grapheme
/// boundary, measured by the buffer's own width policy ([`Cell`]'s).
fn truncate(line: &str, width: usize) -> String {
    let mut cells = 0;
    let mut end = 0;
    for (i, g) in line.grapheme_indices(true) {
        let w = Cell::new(g).display_width();
        if cells + w > width {
            break;
        }
        cells += w;
        end = i + g.len();
    }
    line[..end].to_owned()
}

/// The width of `next`'s leading all-[`Cell::EMPTY`] run, when EL 1 (erase
/// line to start, cursor on its last cell) realizes it more cheaply than
/// printing — the EL-left branch of cellbuf's `transformLine`. The run
/// must outgrow `prev`'s by more than EL 1 costs (prev's own leading
/// blanks erase for free, so only the growth counts), and the erase must
/// not split a wide pair straddling its end. A whole-blank `next` row is
/// left to the ordinary diff: EL-right from column 0 is cheaper.
fn clear_leading(prev_row: &[Cell], next_row: &[Cell]) -> Option<u16> {
    let n_first = next_row.iter().position(|c| *c != Cell::EMPTY)?;
    let o_first = prev_row
        .iter()
        .take(n_first)
        .take_while(|c| **c == Cell::EMPTY)
        .count();
    let cheaper = n_first - o_first > EraseLineToStart.cost();
    (cheaper && !prev_row[n_first].is_continuation()).then_some(n_first as u16)
}

/// A row realignment: `n` blanks inserted (ICH) or cells deleted (DCH) at
/// column `at`, cursor staying put.
enum Shift {
    Insert { at: u16, n: u16 },
    Delete { at: u16, n: u16 },
}

/// Detects whether `next_row` is `prev_row` with a run of cells inserted
/// or deleted mid-row — the ICH/DCH branches of cellbuf's `transformLine`.
///
/// The alignment is anchored at the *last non-blank* cell of each row
/// (strict [`Cell::EMPTY`] blanks, like every pre-pass): if those cells
/// are equal but sit at different columns, walk the matching suffix
/// backwards to the last pair that really differs; the shift happens just
/// right of the walk's end, and everything from there on rides it —
/// beyond the anchors both tails are blank, so the match extends to the
/// margin by construction. Left of the shift the ordinary diff paints as
/// usual (for an insert that includes the `n` opened cells: the caller
/// blanks them in `prev`, realizing the reference's insertCells print).
///
/// Bails, rather than falling back, when a wide pair straddles the cursor
/// or a cut boundary (the nudge right stays sound because the walked
/// suffix pairs are equal), when `next`'s last column isn't blank (an
/// insertion that fills the row pushes real content off — the reference's
/// gate), and when the plain paint is cheaper (per the reference: an
/// insert competes against printing through the pre-walk anchors, a
/// delete against EL-right past `next`'s anchor).
fn detect_shift(prev_row: &[Cell], next_row: &[Cell], caps: Capabilities) -> Option<Shift> {
    let width = next_row.len();
    // Untouched row — and the pre-walk below must see a real difference.
    prev_row.iter().zip(next_row).position(|(p, n)| p != n)?;
    if next_row[width - 1] != Cell::EMPTY {
        return None;
    }
    let o_nb = prev_row.iter().rposition(|c| *c != Cell::EMPTY)?;
    let n_nb = next_row.iter().rposition(|c| *c != Cell::EMPTY)?;
    if o_nb == n_nb || prev_row[o_nb] != next_row[n_nb] {
        return None;
    }

    // Walk the matching suffix back to the last really-differing pair.
    let (mut ol, mut nl) = (o_nb, n_nb);
    while ol > 0 && nl > 0 && prev_row[ol - 1] == next_row[nl - 1] {
        ol -= 1;
        nl -= 1;
    }

    let k = ol.abs_diff(nl);
    let mut at = ol.min(nl) + 1;
    let insert = nl > ol;
    // Nudge off wide-pair seams: the cursor cell in either buffer, and for
    // a delete the far cut boundary (an insert's far boundary is the
    // push-off at `width - k`, which doesn't move — bail below).
    while at + k <= width
        && (prev_row[at].is_continuation()
            || next_row[at].is_continuation()
            || (!insert && at + k < width && prev_row[at + k].is_continuation()))
    {
        at += 1;
    }
    if at + k > width || (insert && prev_row[width - k].is_continuation()) {
        return None;
    }

    if insert {
        let ich = InsertCharacter(k);
        // ICH + the k opened cells painted by the diff, vs. printing
        // through the pre-walk anchors (the reference's putRange). Kept
        // additive: nudging can push `at` past the anchors.
        let m = o_nb.max(n_nb);
        (caps.contains(Capabilities::ICH) && ich.cost() + k + at <= m + 1).then_some(
            Shift::Insert {
                at: at as u16,
                n: k as u16,
            },
        )
    } else {
        let dch = DeleteCharacter(k);
        // DCH vs. printing through next's anchor and erasing the excess.
        // Kept additive: the anchor may sit left of a nudged cursor.
        (caps.contains(Capabilities::DCH) && dch.cost() + at <= EraseLineToEnd.cost() + n_nb)
            .then_some(Shift::Delete {
                at: at as u16,
                n: k as u16,
            })
    }
}

/// The row from which one ED (erase to end of screen) realizes `next` —
/// translated from cellbuf's `clearBottom`. Every row from the returned
/// row down is entirely default blanks in `next`; the returned row is the
/// first that still differs in `prev`. Requires at least *two* differing
/// rows: below that, the per-row EL the ordinary diff emits costs the same
/// as the ED and skips the move.
fn clear_bottom(prev: &Buffer, next: &Buffer) -> Option<u16> {
    let mut top = next.height();
    for y in (0..next.height()).rev() {
        if next.get_row(y).iter().all(|c| *c == Cell::EMPTY) {
            top = y;
        } else {
            break;
        }
    }

    let mut dirty = (top..next.height()).filter(|&y| prev.get_row(y) != next.get_row(y));
    let first = dirty.next()?;
    dirty.next()?;
    Some(first)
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
        // Printing through the last column parked the cursor in the
        // delayed-wrap state; CR exits it and HPA reaches the cell — the
        // row survived, no CUP needed. Only 'O' repaints.
        let frame = rig.frame(Buffer::from_grid([row("hellO")]));
        assert_eq!(payload(&frame), "\r\x1b[5`O");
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
    fn line_clear_is_a_single_el() {
        let mut rig = Rig::new(5, 1);
        rig.frame(Buffer::from_grid([row("hello")]));
        let frame = rig.frame(Buffer::from_grid([row("     ")]));
        // CR out of the delayed-wrap state lands exactly on the target.
        assert_eq!(payload(&frame), "\r\x1b[K");
    }

    #[test]
    fn short_blank_tail_prints_spaces() {
        // Two blanks are cheaper printed than EL'd (3 bytes).
        let mut rig = Rig::new(6, 1);
        rig.frame(Buffer::from_grid([row("abcdef")]));
        let frame = rig.frame(Buffer::from_grid([row("abcd  ")]));
        assert_eq!(payload(&frame), "\r\x1b[5`  ");
    }

    #[test]
    fn bottom_clear_is_one_ed() {
        let mut rig = Rig::new(5, 4);
        rig.frame(Buffer::from_grid([
            row("aaaaa"),
            row("bbbbb"),
            row("ccccc"),
            row("ddddd"),
        ]));
        let frame = rig.frame(Buffer::from_grid([
            row("aaaaa"),
            row("     "),
            row("     "),
            row("     "),
        ]));
        // CR from the delayed-wrap state, VPA up two rows, one ED.
        assert_eq!(payload(&frame), "\r\x1b[2d\x1b[J");
    }

    #[test]
    fn single_blank_row_stays_el() {
        // One dirty row in the blank region: ED buys nothing over the EL
        // the ordinary diff already emits.
        let mut rig = Rig::new(5, 4);
        rig.frame(Buffer::from_grid([
            row("aaaaa"),
            row("bbbbb"),
            row("ccccc"),
            row("ddddd"),
        ]));
        let frame = rig.frame(Buffer::from_grid([
            row("aaaaa"),
            row("bbbbb"),
            row("ccccc"),
            row("     "),
        ]));
        assert_eq!(payload(&frame), "\r\x1b[K");
    }

    #[test]
    fn repeated_cells_use_rep() {
        // Eight identical cells, clear of the wrap column: one print + REP.
        let mut rig = Rig::new(10, 1);
        let frame = rig.frame(Buffer::from_grid([row("aaaaaaaa  ")]));
        assert_eq!(payload(&frame), "\x1b[1;1Ha\x1b[7b");
    }

    #[test]
    fn span_tail_blank_run_uses_ech() {
        // Six blanks with clean text after them on the row: EL would eat
        // the text, ECH erases exactly six and the cursor stays put.
        let mut rig = Rig::new(12, 1);
        rig.frame(Buffer::from_grid([row("abcdefghijkl")]));
        let frame = rig.frame(Buffer::from_grid([row("ab      ijkl")]));
        assert_eq!(payload(&frame), "\r\x1b[3`\x1b[6X");
    }

    #[test]
    fn caps_gate_rep_and_ech() {
        // GNU screen: no REP — the run prints plain. Then no ECH either
        // (Capabilities::None) — the blank run prints as spaces.
        use ansi::Capabilities;
        let mut rig = Rig::new(10, 1);
        rig.presenter = Presenter::new(10, 1, rig.sink.clone()).with_options(EncoderOptions {
            capabilities: Capabilities::from_term("screen-256color"),
            ..EncoderOptions::default()
        });
        let frame = rig.frame(Buffer::from_grid([row("aaaaaaaa  ")]));
        assert_eq!(payload(&frame), "\x1b[1;1Haaaaaaaa");
    }

    #[test]
    fn mid_row_deletion_is_dch() {
        // "XYZ" deleted mid-row: one DCH realigns the tail; the diff then
        // paints only the one residue cell ('d', reached by backspace).
        let mut rig = Rig::new(10, 1);
        rig.frame(Buffer::from_grid([row("abcXYZdef ")]));
        let frame = rig.frame(Buffer::from_grid([row("abcdef    ")]));
        // (the pen is still known from frame 1's EL, so HPA reaches col 5)
        assert_eq!(payload(&frame), "\x1b[5`\x1b[3P\x08d");
    }

    #[test]
    fn mid_row_insertion_is_ich() {
        // "XY" inserted mid-row: one ICH shifts the tail right; the diff
        // paints the opened cells (plus the changed one before them).
        let mut rig = Rig::new(12, 1);
        rig.frame(Buffer::from_grid([row("abcdefgh    ")]));
        let frame = rig.frame(Buffer::from_grid([row("abXYcdefgh  ")]));
        assert_eq!(payload(&frame), "\x1b[4`\x1b[2@\x08XYc");
    }

    #[test]
    fn leading_blank_growth_is_el1() {
        // Eight leading blanks replace text that keeps its tail: EL 1 from
        // the run's last cell erases them all; nothing else repaints.
        let mut rig = Rig::new(10, 1);
        rig.frame(Buffer::from_grid([row("abcdefghij")]));
        let frame = rig.frame(Buffer::from_grid([row("        ij")]));
        assert_eq!(payload(&frame), "\r\x1b[8`\x1b[1K");
    }

    #[test]
    fn caps_gate_ich_and_dch_but_not_el1() {
        // No optional capabilities: shifts fall back to plain painting
        // (gated in the presenter — the commands are imperative), while
        // EL 1 is core ECMA-48 and still fires.
        use ansi::Capabilities;
        let mut rig = Rig::new(10, 1);
        rig.presenter = Presenter::new(10, 1, rig.sink.clone()).with_options(EncoderOptions {
            capabilities: Capabilities::None,
            ..EncoderOptions::default()
        });
        rig.frame(Buffer::from_grid([row("abcXYZdef ")]));
        let frame = rig.frame(Buffer::from_grid([row("abcdef    ")]));
        assert!(
            !payload(&frame).contains('@') && !payload(&frame).contains('P'),
            "{frame:?}"
        );
        let frame = rig.frame(Buffer::from_grid([row("        ef")]));
        assert!(payload(&frame).contains("\x1b[1K"), "{frame:?}");
    }

    #[test]
    fn set_height_shrink_erases_the_abandoned_rows() {
        // Content shrank 3 → 1: the pre-frame erase parks on the first
        // abandoned row (CR out of delayed wrap + RI, the pen survived)
        // and EDs the rest of the display; the frame itself has nothing
        // left to do. The erase rides in front of the sync bracket.
        let sink = Sink::default();
        let mut p = Presenter::new(5, 3, sink.clone());
        let arena = Graphemes::new();
        let mut prev = Buffer::new(5, 3);
        let tall = Buffer::from_grid([row("abcde"), row("fghij"), row("klmno")]);
        p.present(&mut prev, &tall, &arena).unwrap();
        sink.take();

        p.resize_height(1, &arena).unwrap();
        let mut prev = Buffer::from_grid([row("abcde")]);
        let short = Buffer::from_grid([row("abcde")]);
        p.present(&mut prev, &short, &arena).unwrap();
        assert_eq!(sink.take(), format!("\r\x1bM\x1b[J{SYNC_ON}{SYNC_OFF}"));
    }

    #[test]
    fn resize_inline_reanchors_at_the_origin_and_clears() {
        // A terminal *width* resize in inline mode. Three promises: the
        // pen row survives (it's the only anchor to the region origin —
        // forgetting it re-anchored at the region bottom, stacking a
        // stale copy per resize event); the pen column does *not* — it
        // re-establishes absolutely via the delayed-wrap CR (a reflowing
        // terminal drags the cursor column with the rewrapped text);
        // and the frame opens with Move-to-origin + ED and a blanked
        // `prev`, so the repaint never diffs against rewrapped junk.
        let sink = Sink::default();
        let mut p = Presenter::new(8, 2, sink.clone()).with_options(EncoderOptions {
            relative_cursor: true,
            ..EncoderOptions::default()
        });
        let arena = Graphemes::new();
        let mut prev = Buffer::new(8, 2);
        let first = Buffer::from_grid([row("abcdefgh"), row("ijkl    ")]);
        p.present(&mut prev, &first, &arena).unwrap();
        sink.take();

        p.resize_inline(6, 2);
        // `next` equal to the screen model: without the pending clear
        // blanking `prev`, this frame would be empty.
        let mut prev = Buffer::from_grid([row("abcdef"), row("ijkl  ")]);
        let next = Buffer::from_grid([row("abcdef"), row("ijkl  ")]);
        p.present(&mut prev, &next, &arena).unwrap();
        let frame = payload(&sink.take());
        // CR out of the parked column, up to the origin, blank slate…
        assert!(frame.starts_with('\r'), "{frame:?}");
        let up = frame.contains("\x1b[A") || frame.contains("\x1bM");
        assert!(up, "{frame:?}");
        assert!(frame.contains("\x1b[J"), "{frame:?}");
        // …then a full repaint, even though prev == next going in.
        assert!(frame.contains("abcdef"), "{frame:?}");
        assert!(frame.contains("ijkl"), "{frame:?}");
    }

    #[test]
    fn set_height_growth_erases_nothing_and_keeps_the_pen() {
        // Content grew 3 → 5: nothing to erase, and the new rows are
        // reached relatively (CR out of delayed wrap + a created `\n`) —
        // the pen survived the height change.
        let sink = Sink::default();
        let mut p = Presenter::new(5, 3, sink.clone());
        let arena = Graphemes::new();
        let mut prev = Buffer::new(5, 3);
        let short = Buffer::from_grid([row("abcde"), row("fghij"), row("klmno")]);
        p.present(&mut prev, &short, &arena).unwrap();
        sink.take();

        p.resize_height(5, &arena).unwrap();
        let mut prev = Buffer::from_grid([
            row("abcde"),
            row("fghij"),
            row("klmno"),
            row("     "),
            row("     "),
        ]);
        let tall = Buffer::from_grid([
            row("abcde"),
            row("fghij"),
            row("klmno"),
            row("xxxxx"),
            row("     "),
        ]);
        p.present(&mut prev, &tall, &arena).unwrap();
        assert_eq!(sink.take(), format!("{SYNC_ON}\r\nxxxxx{SYNC_OFF}"));
    }

    #[test]
    fn finish_parks_below_the_content() {
        // The pen sat in delayed wrap on the bottom row: CR resolves it
        // (already at the target), and the explicit \r\n breaks onto a
        // fresh line below the content for whatever comes next.
        let sink = Sink::default();
        let mut p = Presenter::new(5, 2, sink.clone());
        let arena = Graphemes::new();
        let mut prev = Buffer::new(5, 2);
        let next = Buffer::from_grid([row("abcde"), row("fghij")]);
        p.present(&mut prev, &next, &arena).unwrap();
        sink.take();

        p.finish(&arena).unwrap();
        assert_eq!(sink.take(), "\r\r\n");
    }

    #[test]
    fn insert_above_writes_history_without_repainting() {
        // Queued history rides in front of the frame: \n at the bottom row
        // scrolls everything up one, CUU climbs to where the content's top
        // row landed, IL re-opens the row (content back in place), the
        // line fills it, and a full SGR reset re-grounds the pen. The
        // screen itself never repaints — the frame is otherwise empty.
        // The line is truncated to the width (5 cells) on push.
        let mut rig = Rig::new(5, 3);
        rig.frame(Buffer::from_grid([
            row("abcde"),
            row("fghij"),
            row("klmno"),
        ]));
        rig.presenter.insert_above("hello world");
        let frame = rig.frame(Buffer::from_grid([
            row("abcde"),
            row("fghij"),
            row("klmno"),
        ]));
        assert_eq!(payload(&frame), "\r\n\x1b[3A\x1b[Lhello\r\n\x1b[0m");
    }

    #[test]
    fn insert_above_queues_one_row_per_line() {
        let mut rig = Rig::new(5, 3);
        rig.frame(Buffer::from_grid([
            row("abcde"),
            row("fghij"),
            row("klmno"),
        ]));
        rig.presenter.insert_above("one\ntwo");
        let frame = rig.frame(Buffer::from_grid([
            row("abcde"),
            row("fghij"),
            row("klmno"),
        ]));
        assert_eq!(payload(&frame), "\r\n\n\x1b[4A\x1b[2Lone\r\ntwo\r\n\x1b[0m");
    }

    #[test]
    fn insert_above_is_dropped_under_the_alt_screen() {
        // The alt screen has no scrollback above — nothing queues, and the
        // identical frame stays a no-op.
        let mut rig = Rig::new(5, 1);
        rig.presenter = Presenter::new(5, 1, rig.sink.clone()).with_options(EncoderOptions {
            alt_screen: true,
            ..EncoderOptions::default()
        });
        rig.frame(Buffer::from_grid([row("hello")]));
        rig.presenter.insert_above("history");
        let frame = rig.frame(Buffer::from_grid([row("hello")]));
        assert_eq!(payload(&frame), "");
    }

    #[test]
    fn relative_mode_first_frame_defines_the_origin() {
        // No CUP in relative/inline mode: the first move CRs to column 0
        // and treats the row the cursor is on as the region origin. The
        // frame ends with the reflow-stable origin park (a lone CR here —
        // the region is one row).
        let mut rig = Rig::new(5, 1);
        rig.presenter = Presenter::new(5, 1, rig.sink.clone()).with_options(EncoderOptions {
            relative_cursor: true,
            ..EncoderOptions::default()
        });
        let frame = rig.frame(Buffer::from_grid([row("hi   ")]));
        assert_eq!(payload(&frame), "\rhi\r");
    }

    #[test]
    fn styled_blank_tail_disqualifies_el() {
        // A trailing blank carrying a foreground isn't what EL leaves
        // behind — the run must be printed, not erased.
        let mut rig = Rig::new(5, 1);
        rig.frame(Buffer::from_grid([row("hello")]));
        let blank = Cell::EMPTY.replaced(Style {
            foreground: Color::Red,
            ..Style::default()
        });
        let frame = rig.frame(Buffer::from_grid([vec![blank; 5]]));
        assert!(!payload(&frame).contains("\x1b[K"), "{frame:?}");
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
