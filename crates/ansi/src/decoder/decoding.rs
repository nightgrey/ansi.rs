use crate::Event;
use crate::decoder::{DecodeExt, Decoded, DecoderFlags};
use std::iter::FusedIterator;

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
    #[must_use]
    pub fn new(slice: &'a [u8]) -> Self {
        Self {
            flags: DecoderFlags::default(),
            buf: slice,
        }
    }

    /// Iterates with the given legacy key-encoding flags.
    #[must_use]
    pub fn with_flags(mut self, flags: DecoderFlags) -> Self {
        self.flags = flags;
        self
    }
}

impl Iterator for Decoding<'_> {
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
                }
            }
        }
        None
    }
}

impl FusedIterator for Decoding<'_> {}
