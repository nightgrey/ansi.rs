use std::iter::FusedIterator;
use crate::decoder::{DecodeExt, Decoded, DecoderFlags};
use crate::Event;

/// A borrowing [`Iterator`] over the [`Event`]s decoded from a byte buffer.
///
/// Construct with [`Decoding::new`]
///
/// ```
/// # use ansi::events::*;
/// use ansi::events::event::Event;
/// # let _ = || {
/// for event in Events::new(b"\x1b[Aa") {
///     let _event: Event = event;
/// }
/// # };
/// ```
#[derive(Debug)]
pub struct Decoding<'a> {
    flags: DecoderFlags,
    buf: &'a [u8],
}

impl<'a> Decoding<'a> {
    /// Iterates the events decoded from `buf`, using default [`DecoderFlags`].
    pub fn new(slice: &'a [u8]) -> Self {
        Self {
            flags: DecoderFlags::default(),
            buf: slice,
        }
    }

    /// Iterates with the given legacy key-encoding flags.
    pub fn with_flags(mut self, flags: DecoderFlags) -> Self {
        self.flags = flags;
        self
    }
}

impl<'a> Iterator for Decoding<'a> {
    type Item = Event;

    fn next(&mut self) -> Option<Event> {
        while !self.buf.is_empty() {
            let decoded = self.buf.decoded_width(self.flags);

            match decoded {
                Decoded::Incomplete => break,
                Decoded::Consumed(n) if n == 0 => break,
                Decoded::Consumed(n) => self.buf = &self.buf[n..],
                Decoded::Event(n, event) => {
                    self.buf = &self.buf[n..];
                    return Some(event);
                },
            }
        }
        None
    }
}

impl<'a> FusedIterator for Decoding<'a> {}
