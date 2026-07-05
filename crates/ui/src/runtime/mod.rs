mod document;
pub use document::*;

mod runtime;
pub use runtime::*;

mod document_runtime;
pub use document_runtime::*;

mod canvas_runtime;
pub use canvas_runtime::*;

use crate::Buffer;

/// A double-buffered [`Buffer`]. The front holds the last rendered frame
/// (what the terminal is assumed to be showing); the back is where the next
/// frame is painted. Call [`swap`](Self::swap) after the frame has been
/// applied to the terminal.
#[derive(Debug, Clone)]
pub struct DoubleBuffer {
    pub front: Buffer,
    pub back: Buffer,
}

impl DoubleBuffer {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            front: Buffer::new(width, height),
            back: Buffer::new(width, height),
        }
    }

    pub fn swap(&mut self) {
        std::mem::swap(&mut self.front, &mut self.back);
    }

    pub fn both(&mut self) -> (&mut Buffer, &mut Buffer) {
        (&mut self.front, &mut self.back)
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.front.resize(width, height);
        self.back.resize(width, height);
    }

    pub fn clear(&mut self) {
        self.front.clear();
        self.back.clear();
    }
}
