use crate::{DecoderEncoding, Event, decode};
use derive_more::{Deref, DerefMut};
use utils::Incremental;

/// A [`Iterator`] over the [`Event`]s from a byte buffer.
///
/// There are two modes. They differ in how they treat potentially incomplete sequences:
///
///   - [`Draining`] waits for incomplete sequences to be completed.
///   - [`Flushing`] flushes all valid sequences.
///
/// ```
/// use ansi::{Decoding, Draining, Event, Flushing};
///
/// let drained = Decoding::new(b"\x1b[Aa");
/// let flushed = Flushing::new(b"\x1b[Aa");
///
/// ```
pub type Decoding<'a> = Draining<'a>;

#[derive(Debug, Clone)]
pub struct Inner<'a> {
    buf: &'a [u8],
    pos: usize,
    encoding: DecoderEncoding,
}

impl<'a> Inner<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            encoding: DecoderEncoding::None,
        }
    }

    pub fn with_encoding(mut self, encoding: DecoderEncoding) -> Self {
        self.encoding = encoding;
        self
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn draining(&mut self) -> Draining<'a> {
        Draining(self.clone())
    }

    pub fn flushing(&mut self) -> Flushing<'a> {
        Flushing(self.clone())
    }
}

#[derive(Debug, Clone, Deref, DerefMut)]
pub struct Draining<'a>(Inner<'a>);
impl<'a> Draining<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self(Inner::new(buf))
    }
}
impl<'a> Iterator for Draining<'a> {
    type Item = Event;

    fn next(&mut self) -> Option<Self::Item> {
        while self.pos < self.buf.len() {
            match decode(&self.buf[self.pos..], self.encoding, true) {
                Incremental::Some(event, len) => {
                    self.pos += len;
                    return Some(event);
                }
                Incremental::None(0) => break,
                Incremental::None(len) => self.pos += len,
            }
        }

        None
    }
}

#[derive(Debug, Clone, Deref, DerefMut)]
pub struct Flushing<'a>(Inner<'a>);
impl<'a> Flushing<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self(Inner::new(buf))
    }
}
impl<'a> Iterator for Flushing<'a> {
    type Item = Event;

    fn next(&mut self) -> Option<Self::Item> {
        while self.pos < self.buf.len() {
            match decode(&self.buf[self.pos..], self.encoding, false) {
                Incremental::Some(event, len) => {
                    self.pos += len;
                    return Some(event);
                }
                Incremental::None(0) => break,
                Incremental::None(len) => self.pos += len,
            }
        }

        None
    }
}
