//! Bytes → [`Event`] decoder, translated from charm's `ultraviolet` decoder
//! (see `parse.reference.go`).
//!
//! Sequences that would decode to events outside the currently defined
//! [`Event`] set — cursor position reports, device attributes, mode reports,
//! terminal capability/version/color replies, clipboard, kitty graphics,
//! bracketed-paste markers, window ops — are still recognized and consumed,
//! but produce no event. Their decoding logic is kept under `#[cfg(any())]`
//! (compiled out, but still parsed and formatted) so the corresponding
//! `Event` variants can be restored without re-translating; search for
//! `@RESTORE`.
//!
//! The same "consume, no event" shape covers unknown sequences. Truncation
//! is handled by [`decode`]'s `more` flag: while further input may still
//! arrive, a buffer that ends mid-sequence — including a lone ESC or an
//! `ESC <intro>` pair, which more input may reinterpret — yields
//! [`Incremental::Incomplete`] instead of a guess. Decoding with `more = false`
//! (the buffer is final) restores the eager behavior everywhere, and is
//! what [`events`]/[`events_with`]/[`Events`] do. [`Decoder`] wraps this
//! into a streaming feed/drain interface with a carry buffer.
//!
//! Omitted from the reference: `UseTerminfo` and everything Windows/Win32
//! (`CSI _` input mode, control-key-state translation), and all `text`
//! synthesis — [`KeyEvent`] carries no text.

use crate::decode;
use crate::decoder::DecoderOptions;
use crate::events::Event;
use smallvec::SmallVec;
use utils::Incremental;

/// A streaming bytes → [`Event`] decoder: [`feed`](Self::feed) it raw
/// input chunks as they arrive, drain events with
/// [`decode`](Self::decode). Bytes that end mid-sequence are held back
/// and re-decoded once the next chunk arrives — or decoded eagerly on
/// `decode(false)` once the caller knows no continuation is coming (e.g.
/// an escape-key timeout expired).
#[derive(Debug, Default)]
pub struct Decoder<const N: usize = 128> {
    buf: SmallVec<u8, N>,
    flags: DecoderOptions,
}

impl<const N: usize> Decoder<N> {
    /// A decoder using the given legacy key-encoding flags.
    #[must_use]
    pub fn with_flags(mut self, flags: DecoderOptions) -> Self {
        self.flags = flags;
        self
    }

    /// Appends a chunk of raw input.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Whether bytes are held back awaiting more input.
    #[must_use]
    pub fn has_pending(&self) -> bool {
        !self.buf.is_empty()
    }

    pub fn remaining(&self) -> &[u8] {
        &self.buf
    }

    /// Decodes the next event out of the buffered input. `more` says
    /// whether further input may still arrive; see [`decode`](self::decode).
    ///
    /// `None` means the buffered input is exhausted — either empty, or
    /// (when `more` is true) a held-back tail that needs more input;
    /// distinguish via [`has_pendingDecoded, `](Self::has_pending).
    pub fn decode(&mut self, more: bool) -> Option<Event> {
        let mut consumed = 0;
        let mut out = None;
        loop {
            match decode(&self.buf[consumed..], self.flags, more) {
                Incremental::Ok(event, len) => {
                    consumed += len;
                    out = Some(event);
                    break;
                }
                Incremental::Advance(len) => match len {
                    0 => break,
                    len if len == self.buf.len() => break,
                    len => consumed += len,
                },
            }
        }
        self.buf.drain(..consumed);
        out
    }
}

impl Decoder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity<const N: usize>(capacity: usize) -> Decoder<N> {
        Decoder {
            buf: SmallVec::with_capacity(capacity),
            flags: DecoderOptions::default(),
        }
    }
}
