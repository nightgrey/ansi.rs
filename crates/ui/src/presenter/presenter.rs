
// ═══════════════════════════════════════════════════════════════════════
// Presenter — frame assembly
// ═══════════════════════════════════════════════════════════════════════

use std::io;
use std::io::{BufWriter, Write};
use ansi::{Mode, Reset, Set, Write as _};
use utils::CountingWriter;
use crate::{Buffer, Cell};
use crate::presenter::{detect_scroll, Coalesce, Command, Commands, DirtySpans};
use crate::presenter::encoder::Encoder;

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
        next: &mut Buffer,
    ) -> io::Result<()> {
        self.before_present()?;

        if let Some(scroll) = detect_scroll(&self.prev, next) {
            self.encoder.reset_bg(&mut self.writer)?; // the BCE invariant
            self.encoder.encode(Command::Scroll { top: scroll.top, bottom: scroll.bottom, by: scroll.by }, &mut self.writer)?;
            scroll.apply_to(&mut self.prev);
        }

        for cmd in Commands::from_coalesced_spans(&self.prev, next) {
            dbg!(&cmd);
            self.encoder.encode(cmd, &mut self.writer)?;
        }

        self.after_present()?;

        std::mem::swap(&mut self.prev, next); // reuses the allocation; if the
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

#[cfg(test)]
mod tests {
    use crate::Routine;
    use super::*;

    #[test]
    fn test_presenter() {
        let mut writer = Vec::new();
        {
        let mut presenter = Presenter::new(10, 10, &mut writer);
        let mut next = Buffer::from_procedural(Routine::Chessboard, 10, 10);
        presenter.present(&mut next).unwrap();
        }
        dbg!(&String::from_utf8(writer).unwrap());
    }
}
