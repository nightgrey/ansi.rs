
// ═══════════════════════════════════════════════════════════════════════
// Presenter — frame assembly
// ═══════════════════════════════════════════════════════════════════════

use std::io;
use std::io::Write;
use crate::Buffer;
use crate::present::{detect_scroll, Coalesce, Command, Commands, DirtySpans};
use crate::present::encoder::Encoder;

const MAX_GAP: u16 = 4;

pub struct Presenter {
    prev: Buffer,
    enc: Encoder,
    out: Vec<u8>,
}

impl Presenter {
    /// First frame diffs against an empty buffer ⇒ full paint. Resize:
    /// recreate the Presenter (or add a `resize()` that rebuilds prev
    /// and invalidates the encoder cursor).
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            prev: Buffer::new(width, height),
            enc: Encoder::new(height),
            out: Vec::with_capacity(8192),
        }
    }

    pub fn present(
        &mut self,
        next: &Buffer,
        w: &mut impl Write,
    ) -> io::Result<()> {
        self.out.clear();
        self.out.extend(b"\x1b[?2026h"); // synchronized output: begin

        if let Some(op) = detect_scroll(&self.prev, next) {
            self.enc.reset_bg(&mut self.out); // the BCE invariant
            self.enc.encode(Command::from(op), &mut self.out);
            op.apply_to(&mut self.prev); // model the terminal
        }

        let spans = Coalesce::new(DirtySpans::new(&self.prev, next), MAX_GAP);
        for cmd in Commands::new(next, spans) {
            self.enc.encode(cmd, &mut self.out)?;
        }

        self.out.extend(b"\x1b[?2026l"); // synchronized output: end
        w.write_all(&self.out)?;

        self.prev.clone_from(next); // reuses the allocation; if the
        // render loop owns `next` per frame, mem::swap is the zero-copy
        // version.
        Ok(())
    }
}
