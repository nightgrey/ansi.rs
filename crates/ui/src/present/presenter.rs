
// ═══════════════════════════════════════════════════════════════════════
// Presenter — frame assembly
// ═══════════════════════════════════════════════════════════════════════

use std::io;
use std::io::{BufWriter, Write};
use ansi::{Mode, Reset, Set, Write as _};
use utils::CountingWriter;
use crate::{Buffer, Cell};
use crate::present::{detect_scroll, Coalesce, Command, Commands, DirtySpans};
use crate::present::encoder::Encoder;

const MAX_GAP: u16 = 4;

pub struct Presenter<W: Write> {
    prev: Buffer,
    encoder: Encoder,
    writer: CountingWriter<BufWriter<W>>,
}

impl<W: Write> Presenter<W> {
    /// First frame diffs against an empty buffer ⇒ full paint. Resize:
    /// recreate the Presenter (or add a `resize()` that rebuilds prev
    /// and invalidates the encoder cursor).
    pub fn new(width: u16, height: u16, w: W) -> Self {
        Self {
            prev: Buffer::new(width, height),
            encoder: Encoder::new(height),
            writer: CountingWriter::new(BufWriter::new(w)),
        }
    }
    pub fn present(
        &mut self,
        next: &Buffer,
    ) -> io::Result<()> {
        self.before_present()?;

        pub fn scroll(buf: &mut Buffer, top: u16, bottom: u16, by: i16) {
            let w = buf.width as usize;
            let (top, bot) = (top as usize, bottom as usize);
            let region = &mut buf[top * w..(bot + 1) * w];
            let k = by.unsigned_abs() as usize * w;
            if by > 0 {
                region.rotate_left(k);
                let n = region.len();
                region[n - k..].fill(Cell::EMPTY);
            } else {
                region.rotate_right(k);
                region[..k].fill(Cell::EMPTY);
            }
        }
        if let Some(scroll) = detect_scroll(&self.prev, next) {
            self.encoder.reset_bg(&mut self.writer)?; // the BCE invariant
            self.encoder.encode(Command::Scroll { top: scroll.top, bottom: scroll.bottom, by: scroll.by }, &mut self.writer)?;
            scroll.apply_to(&mut self.prev);
        }

        for cmd in Commands::from_coalesced_spans(&self.prev, next) {
            self.encoder.encode(cmd, &mut self.writer)?;
        }

        self.after_present()?;

        self.prev.clone_from(next); // reuses the allocation; if the
        // render loop owns `next` per frame, mem::swap is the zero-copy
        // version.
        Ok(())
    }

    fn before_present(&mut self) -> io::Result<()> {
        self.writer.reset();
        self.writer.write_escape(Set(Mode::SynchronizedOutput))?;
        Ok(())
    }

    fn after_present(&mut self) -> io::Result<()> {
        self.writer.write_escape(Reset(Mode::SynchronizedOutput))?;
        self.writer.flush()?;
        Ok(())
    }

}
