use crate::{Graphemes, Buffer, BufferDrawingContext, Document, Presenter};
use geometry::{Bounded, Size};
use std::io;

pub struct Runtime<'a, W: io::Write> {
    size: Size,
    document: Document<'a>,
    buffer: DoubleBuffer,
    arena: Graphemes,
    presenter: Presenter<W>,
    invalidated: bool,
}

impl<'a, W: io::Write> Runtime<'a, W> {
    pub fn new(width: u16, height: u16, writer: W) -> Self {
        Self {
            size: Size::new(width, height),
            document: Document::new(),
            buffer: DoubleBuffer::new(width, height),
            arena: Graphemes::new(),
            presenter: Presenter::new(width, height, writer),
            invalidated: true,
        }
    }
    
    pub fn document_mut(&mut self) -> &mut Document<'a> {
        &mut self.document
    }

    pub fn layout(&mut self) {
        self.document.compute_layout(self.size);
    }

    pub fn paint(&mut self) -> io::Result<()> {
        self.buffer.back.clear();
        self.document.paint(&mut BufferDrawingContext::new(&mut self.buffer.back, &mut self.arena))
    }

    pub fn present(&mut self) -> io::Result<()> {
        let back = &mut self.buffer.back;
        let front = &mut self.buffer.front;
        let arena = &mut self.arena;

        self.presenter.present(front, back)?;
        self.presenter.flush()?;
        Ok(())
    }

    pub fn render(&mut self) -> io::Result<()> {
        if self.invalidated {
            self.document.invalidate();
        }
        self.layout();
        self.paint()?;
        self.present()?;

        self.buffer.swap();

        Ok(())
    }

    pub fn invalidate(&mut self) {
        self.invalidated = true;
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        if self.size.width != width || self.size.height != height {
            self.size.width = width;
            self.size.height = height;

            self.buffer.resize(width, height);
            self.presenter.resize(width, height);
        }
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
        self.presenter.clear();
        self.document.clear();
        self.buffer.clear();
    }
}


// A double-buffered [`Buffer`]. The front holds the last rendered frame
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

    pub fn front(&self) -> &Buffer {
        &self.front
    }

    pub fn front_mut(&mut self) -> &mut Buffer {
        &mut self.front
    }

    pub fn back(&self) -> &Buffer {
        &self.back
    }

    pub fn back_mut(&mut self) -> &mut Buffer {
        &mut self.back
    }

    pub fn both(&self) -> (&Buffer, &Buffer) {
        (self.front(), self.back())
    }

    pub fn swap(&mut self) {
        std::mem::swap(&mut self.front, &mut self.back);
    }

    pub fn size(&self) -> Size {
        self.front().size()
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

