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
//! [`Decoded::Incomplete`] instead of a guess. Decoding with `more = false`
//! (the buffer is final) restores the eager behavior everywhere, and is
//! what [`events`]/[`events_with`]/[`Events`] do. [`Decoder`] wraps this
//! into a streaming feed/drain interface with a carry buffer.
//!
//! Omitted from the reference: `UseTerminfo` and everything Windows/Win32
//! (`CSI _` input mode, control-key-state translation), and all `text`
//! synthesis — [`KeyEvent`] carries no text.

use crate::events::{ Event, ModifierKey};
use utils::bitflags;
use super::{decode, Decoded};

/// A streaming bytes → [`Event`] decoder: [`feed`](Self::feed) it raw
/// input chunks as they arrive, drain events with
/// [`decode`](Self::decode). Bytes that end mid-sequence are held back
/// and re-decoded once the next chunk arrives — or decoded eagerly on
/// `decode(false)` once the caller knows no continuation is coming (e.g.
/// an escape-key timeout expired).
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
    flags: DecoderFlags,
}

impl Decoder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A decoder using the given legacy key-encoding flags.
    #[must_use]
    pub fn with_flags(mut self, flags: DecoderFlags) -> Self {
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
                Decoded::Ok(event, len) => {
                    consumed += len;
                    out = Some(event);
                    break;
                }
                // The zero guard protects against a stalled contract
                // violation, same as in `Events`.
                Decoded::Advance(len) => if len > 0 { consumed += len } else { break },
            }
        }
        self.buf.drain(..consumed);
        out
    }
}

bitflags!(pub struct DecoderFlags(u8) {
    /// When this flag is set, the driver will treat both Ctrl+Space and Ctrl+@
    /// as the same key sequence.
    ///
    /// Historically, the ANSI specs generate NUL (0x00) on both the Ctrl+Space
    /// and Ctrl+@ key sequences. This flag allows the driver to treat both as
    /// the same key sequence.
    CtrlAt = 0,

    /// When this flag is set, the driver will treat the Tab key and Ctrl+I as
    /// the same key sequence.
    ///
    /// Historically, the ANSI specs generate HT (0x09) on both the Tab key and
    /// Ctrl+I. This flag allows the driver to treat both as the same key
    /// sequence.
    CtrlI = 1,

    /// When this flag is set, the driver will treat the Enter key and Ctrl+M as
    /// the same key sequence.
    ///
    /// Historically, the ANSI specs generate CR (0x0D) on both the Enter key
    /// and Ctrl+M. This flag allows the driver to treat both as the same key.
    CtrlM = 2,

    /// When this flag is set, the driver will treat Escape and Ctrl+[ as
    /// the same key sequence.
    ///
    /// Historically, the ANSI specs generate ESC (0x1B) on both the Escape key
    /// and Ctrl+[. This flag allows the driver to treat both as the same key
    /// sequence.
    CtrlOpenBracket = 3,

    /// When this flag is set, the driver will send a BS (0x08 byte) character
    /// instead of a DEL (0x7F byte) character when the Backspace key is
    /// pressed.
    ///
    /// The VT100 terminal has both a Backspace and a Delete key. The VT220
    /// terminal dropped the Backspace key and replaced it with the Delete key.
    /// Both terminals send a DEL character when the Delete key is pressed.
    /// Modern terminals and PCs later readded the Delete key but used a
    /// different key sequence, and the Backspace key was standardized to send a
    /// DEL character.
    Backspace = 4,

    /// When this flag is set, the driver will recognize the Find key instead of
    /// treating it as a Home key.
    ///
    /// The Find key was part of the VT220 keyboard, and is no longer used in
    /// modern day PCs.
    Find = 5,

    /// When this flag is set, the driver will recognize the Select key instead
    /// of treating it as a End key.
    ///
    /// The Symbol key was part of the VT220 keyboard, and is no longer used in
    /// modern day PCs.
    Select = 6,

    /// When this flag is set, the driver will preserve function keys (F13-F63)
    /// as symbols.
    ///
    /// Since these keys are not part of today's standard 20th century keyboard,
    /// we treat them as F1-F12 modifier keys i.e. ctrl/shift/alt + Fn combos.
    /// Key definitions come from Terminfo, this flag is only useful when
    /// FlagTerminfo is not set.
    FKeys = 7
});

pub trait DecodeExt {
    fn decode(&self) -> Decoded;
}

impl<T: AsRef<[u8]>> DecodeExt for T {
    fn decode(&self) -> Decoded {
        decode(self.as_ref(), DecoderFlags::None, false)
    }
}
