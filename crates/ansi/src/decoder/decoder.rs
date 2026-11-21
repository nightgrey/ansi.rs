use super::decode;
use crate::{DecoderEncoding, Event};
use itertools::Itertools;
use memspan::Needles;
use thiserror::Error;
use utils::Incremental;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DecoderError {
    #[error("[`Decoder::feed`] was called after [`Decoder::finish`]")]
    Closed,
}

/// Streaming decoder for terminal input. Owns no I/O and no clock.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    encoding: DecoderEncoding,
}

impl Decoder {
    /// Constructs a decoder with the given options. No bytes are read or
    /// buffered here.
    pub fn new() -> Self {
        Self::default()
    }
    /// Constructs a decoder with the given capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(capacity),
            encoding: DecoderEncoding::None,
        }
    }

    pub fn set_flags(&mut self, flags: DecoderEncoding) {
        self.encoding = flags;
    }

    #[must_use]
    pub fn with_flags(mut self, flags: DecoderEncoding) -> Self {
        self.set_flags(flags);
        self
    }

    pub fn run(&mut self, bytes: &[u8], f: impl FnMut(Event)) {
        self.run_impl(bytes, true, f);
    }

    /// Returns the next event.
    pub fn next(&mut self) -> Option<Event> {
        self.next_impl(true)
    }

    /// Returns the next tail.
    pub fn tail(&mut self) -> Option<Event> {
        self.next_impl(false)
    }

    /// Appends raw bytes to the internal buffer.
    ///
    /// `feed` never emits events; retrieve them with [`next`](Self::next).
    /// Bytes are consumed strictly in the order fed; calling `feed` multiple
    /// times with partial slices of the same sequence is expected.
    ///
    /// # Errors
    /// * [`FeedError::Closed`] if called after [`finish`](Self::flush).
    /// * [`FeedError::BufferFull`] if the append would exceed
    ///   `max_buffered_bytes`. On error, the buffer is unchanged.
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes)
    }

    pub fn drain(&mut self) -> Drain {
        Drain::new(self)
    }

    pub fn drain_with(&mut self, f: impl FnMut(Event)) {
        self.run_impl(&[], true, f);
    }

    pub fn drain_into<'a, E: Extend<Event>>(&'a mut self, collection: &'a mut E) -> &'a mut E
    where
        Self: Sized,
    {
        collection.extend(self.drain());
        collection
    }


    pub fn flush(&mut self) -> Flush {
        Flush::new(self)
    }

    pub fn flush_with(&mut self, f: impl FnMut(Event)) {
        self.run_impl(&[], false, f);
    }

    pub fn flush_into<'a, E: Extend<Event>>(&'a mut self, collection: &'a mut E) -> &'a mut E
    where
        Self: Sized,
    {
        collection.extend(self.flush());
        collection
    }

    /// Number of raw bytes currently buffered but not yet decoded.
    ///
    /// Non-zero after `next` returns `None` is *normal*: the decoder is
    /// waiting for more bytes to complete a sequence. Expose this so the
    /// caller can enforce memory bounds or detect a stalled stream.
    pub fn remaining(&self) -> &[u8] {
        &self.buffer
    }

    /// Whether any bytes remain buffered. Equivalent to
    /// `remaining().is_empty()`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Whether any bytes remain buffered. Equivalent to
    /// `remaining().is_empty()`.
    #[must_use]
    pub fn has_pending(&self) -> bool {
        !self.buffer.is_empty()
    }

    /// Discards all buffered bytes and clears all pending state. Reusable
    /// after a fatal parse error or terminal reset. Does *not* preserve the
    /// `finished` flag — a reset decoder accepts `feed` again.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    fn run_impl(&mut self, bytes: &[u8], more: bool, mut f: impl FnMut(Event)) {
        let mut buffer = std::mem::take(&mut self.buffer);
        let is_buffered = !buffer.is_empty();
        if is_buffered {
            buffer.extend_from_slice(bytes);
        }
        let data: &[u8] = if is_buffered { &buffer } else { bytes };

        let mut i = 0;
        while i < data.len() {
            match decode(&data[i..], self.encoding, more) {
                // your stateless parser
                Incremental::Some(event, n) => {
                    f(event);
                    i += n;
                }
                Incremental::None(0) if more => break,
                Incremental::None(0) => i = data.len(),
                Incremental::None(n) => i += n,
            }
        }

        if more {
            if is_buffered {
                buffer.drain(..i);
            } else {
                buffer.clear();
                buffer.extend_from_slice(&bytes[i..]);
            }
        } else {
            buffer.clear();
        }
        self.buffer = buffer;
    }

    fn next_impl(&mut self, more: bool) -> Option<Event> {
        let mut i = 0;
        let mut result = None;
        while i < self.buffer.len() {
            match decode(&self.buffer[i..], self.encoding, more) {
                Incremental::Some(event, n) => {
                    i += n;
                    result = Some(event);
                    break;
                }
                Incremental::None(0) => break,
                Incremental::None(n) => i += n,
            }
        };

        self.buffer.drain(..i);
        result
    }
}

pub struct Iter<'a, const MORE: bool> {
    inner: &'a mut Decoder,
    pos: usize,
}

impl<'a, const MORE: bool> Iter<'a, MORE> {
    fn new(decoder: &'a mut Decoder) -> Self {
        Self {
            inner: decoder,
            pos: 0,
        }
    }
}

impl<'a, const MORE: bool> Iterator for Iter<'a, MORE> {
    type Item = Event;

    fn next(&mut self) -> Option<Self::Item> {
        while self.pos < self.inner.remaining().len() {
            match decode(&self.inner.buffer[self.pos..], self.inner.encoding, MORE) {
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

impl<'a, const MORE: bool> Drop for Iter<'a, MORE> {
    fn drop(&mut self) {
        self.inner.buffer.drain(..self.pos);
    }
}

pub type Drain<'a> = Iter<'a, true>;
pub type Flush<'a> = Iter<'a, false>;

impl<'a> IntoIterator for &'a mut Decoder {
    type Item = Event;
    type IntoIter = Drain<'a>;
    fn into_iter(self) -> Self::IntoIter {
        self.drain()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maybe::Maybe;

    #[test]
    fn skip_only_buffer_drains() {
        // Primary device-attributes reply: CSI ? Ps c — reported as a
        // sequence, and the buffer is left empty.
        let mut d = Decoder::new();
        d.push(b"\x1b[?1;2c");
        assert!(d.next().is_some_and(|event| event.is_sequence()));
        assert!(d.is_empty(), "a complete sequence must drain, not stall",);
    }

    #[test]
    fn skip_only_buffer_drains_with_finish() {
        let mut d = Decoder::new();
        d.push(b"\x1b[?1;2c");
        assert!(d.next().is_some_and(|event| event.is_sequence()));
        assert!(d.is_empty());
    }

    #[test]
    fn split_escape_held_until_flush() {
        let mut d = Decoder::new();
        d.push(b"\x1b");
        assert!(d.next().is_none(), "lone ESC must be held back");
        assert!(!d.is_empty());

        assert!(d.tail().is_some(), "ESC finalizes to the Escape key");
        assert!(d.is_empty());
    }

    #[test]
    fn decode_one_at_a_time() {
        let mut d = Decoder::new();
        d.push(b"ab");
        assert!(d.next().is_some());
        assert!(d.next().is_some());
        assert!(d.next().is_none());
        assert!(d.is_empty());
    }

    #[test]
    fn skip_then_events_then_tail() {
        // A sequence, then 'a', then a held-back partial ESC.
        let mut d = Decoder::new();
        d.push(b"\x1b[?1;2c");
        d.push(b"a");
        d.push(b"\x1b");

        assert!(
            d.next().is_some_and(|event| event.is_sequence()),
            "the device-attributes reply drains first",
        );
        assert!(d.next().is_some(), "'a' is decodable");
        assert!(d.next().is_none(), "lone ESC is held back");
        assert_eq!(d.remaining(), b"\x1b");
        assert!(d.tail().is_some(), "ESC finalizes to the Escape key");
        assert!(d.is_empty());
    }
}
