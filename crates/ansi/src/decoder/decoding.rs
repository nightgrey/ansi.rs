use crate::Event;
use crate::decoder::decode::{DecoderFlags, decode};
use std::iter::FusedIterator;
use utils::Incremental;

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
#[derive(Debug, Clone)]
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
        while self.buf.len() > 0 {
            match decode(self.buf, self.flags, false) {
                Incremental::Advance(i) => match i {
                    0 => break,
                    i if i == self.buf.len() => {
                        break;
                    }
                    i => {
                        self.buf = &self.buf[i..];
                    }
                },
                Incremental::Ok(event, i) => {
                    self.buf = &self.buf[i..];
                    return Some(event);
                }
            }
        }
        None
    }
}

impl FusedIterator for Decoding<'_> {}
