use crate::{Event};
use std::iter::FusedIterator;
use crate::decoder::decode::{decode, Decoded, DecoderFlags};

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
            let decoded = decode(self.buf, self.flags, false);

            match decoded {
                Decoded::Advance(len) => match len {
                    0 => break,
                    len if len == self.buf.len() => {
                        break;
                    },
                    len => {
                        self.buf = &self.buf[len..];
                    }
                }
                Decoded::Ok(event, len) => {
                    self.buf = &self.buf[len..];
                    return Some(event);
                }
            }
        }
        None
    }
}

impl FusedIterator for Decoding<'_> {}
