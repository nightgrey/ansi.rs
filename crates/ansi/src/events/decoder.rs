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

use super::*;
use crate::Control::*;
use crate::events::Event;
use crate::events::{KeyEvent, KeyKind};
use std::io::Read;
use std::iter::FusedIterator;

/// A borrowing [`Iterator`] over the [`Event`]s decoded from a byte buffer.
///
/// Construct with [`Events::new`]
///
/// ```
/// # use ansi::events::*;
/// use ansi::events::core::event::Event;
/// # let _ = || {
/// for event in Events::new(b"\x1b[Aa") {
///     let _event: Event = event;
/// }
/// # };
/// ```
#[derive(Debug)]
pub struct Events<'a> {
    flags: DecoderFlags,
    buf: &'a [u8],
}

impl<'a> Events<'a> {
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

impl<'a> Iterator for Events<'a> {
    type Item = Event;

    fn next(&mut self) -> Option<Event> {
        while !self.buf.is_empty() {
            let (n, event) = self.buf.events_with(self.flags);
            // `decode` promises progress on non-empty input; guard against a
            // stall so a contract violation can't infinite-loop the iterator.
            if n == 0 {
                break;
            }
            self.buf = &self.buf[n..];
            if event.is_some() {
                return event;
            }
        }
        None
    }
}

impl<'a> FusedIterator for Events<'a> {}

/// Decodes terminal input events from a byte buffer. Terminal input events
/// are typically encoded as Unicode or ASCII characters, control codes, or
/// ANSI escape sequences.
///
/// Returns the length of the decoded byte sequence along with an recognized event.
pub fn events(buf: &[u8]) -> (usize, Option<Event>) {
    events_with(buf, DecoderFlags::None)
}

/// Decodes terminal input events from a byte buffer with the given [`DecoderFlags`].
///
/// Terminal input events are typically encoded as Unicode or ASCII characters,
/// control codes, or ANSI escape sequences.
///
/// Returns the length of the decoded byte sequence along with an recognized event.
pub fn events_with(buf: &[u8], flags: DecoderFlags) -> (usize, Option<Event>) {
    decode_inner(buf, flags, false)
}

/// The outcome of decoding one event from the front of a byte buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoded {
    /// `len` bytes decoded into `event`.
    Event { len: usize, event: Event },
    /// `len` bytes were recognized and consumed but decode to no event —
    /// dropped replies, unknown or cancelled sequences.
    Consumed { len: usize },
    /// The buffer ends inside what may still become a valid sequence (or
    /// a lone ESC that more input may reinterpret). Nothing was consumed;
    /// feed more input and decode again — with `more = false` once no
    /// continuation can arrive, which decodes the tail eagerly instead.
    Incomplete,
}

/// Decodes one event from the front of `buf`.
///
/// `more` says whether further input may still arrive — a streaming read
/// can split an escape sequence (or a code point) across chunks. While it
/// is true, a buffer ending mid-sequence yields [`Decoded::Incomplete`]
/// rather than a guess; with `more = false` the tail is decoded eagerly
/// (a lone ESC is the Escape key, `ESC [` is alt+[), matching
/// [`events_with`].
pub fn decode(buf: &[u8], flags: DecoderFlags, more: bool) -> Decoded {
    match decode_inner(buf, flags, more) {
        (0, None) => Decoded::Incomplete,
        (len, Some(event)) => Decoded::Event { len, event },
        (len, None) => Decoded::Consumed { len },
    }
}

/// Worker shared by the batch API ([`events_with`]) and [`decode`].
///
/// Contract: on non-empty input, `(0, None)` means the buffer ends
/// mid-sequence and is only ever returned when `more` is true; every
/// other return consumes at least one byte.
fn decode_inner(buf: &[u8], flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if buf.is_empty() {
        return (0, None);
    }

    match buf[0] {
        ESC => {
            if buf.len() == 1 {
                if more {
                    // More input may turn this into an escape sequence
                    // or an alt-chord.
                    return (0, None);
                }
                // Escape key
                return (1, Some(Event::Key(KeyEvent::Down(Code::Escape))));
            }

            match buf[1] {
                b'O' => parse_ss3(buf, flags, more), // Esc-prefixed SS3
                b'P' => parse_dcs(buf, flags, more), // Esc-prefixed DCS
                b'[' => parse_csi(buf, flags, more), // Esc-prefixed CSI
                b']' => parse_osc(buf, flags, more), // Esc-prefixed OSC
                b'_' => parse_apc(buf, flags, more), // Esc-prefixed APC
                b'^' => parse_st_terminated(PM, b'^', None, buf, flags, more),
                b'X' => parse_st_terminated(SOS, b'X', None, buf, flags, more),
                _ => {
                    let (n, event) = decode_inner(&buf[1..], flags, more);
                    if n == 0 && event.is_none() {
                        // The alt-prefixed tail is itself incomplete.
                        return (0, None);
                    }
                    if let Some(Event::Key(mut key_event)) = event
                        && key_event.kind == KeyKind::Down
                    {
                        key_event.meta |= Meta::Alt;
                        return (n + 1, Some(Event::Key(key_event)));
                    }

                    // Not a key sequence, nor an alt modified key
                    // sequence. In that case, just report a single escape
                    // key.
                    (1, Some(Event::Key(KeyEvent::Down(Code::Escape))))
                }
            }
        }
        SS3 => parse_ss3(buf, flags, more),
        DCS => parse_dcs(buf, flags, more),
        CSI => parse_csi(buf, flags, more),
        OSC => parse_osc(buf, flags, more),
        APC => parse_apc(buf, flags, more),
        PM => parse_st_terminated(PM, b'^', None, buf, flags, more),
        SOS => parse_st_terminated(SOS, b'X', None, buf, flags, more),
        b => {
            if b <= US || b == DEL || b == b' ' {
                (1, Some(parse_control(b, flags)))
            } else if (0x80..=0x9F).contains(&b) {
                // C1 control code. UTF-8 never starts with a C1 control
                // code; encode these as Ctrl+Alt+<code - 0x40>.
                let key = Code::Char((b - 0x40) as char);
                (
                    1,
                    Some(Event::Key(
                        KeyEvent::Down(key).with_meta(Meta::Ctrl | Meta::Alt),
                    )),
                )
            } else {
                parse_utf8(buf, flags, more)
            }
        }
    }
}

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
    pub fn new() -> Self {
        Self::default()
    }

    /// A decoder using the given legacy key-encoding flags.
    pub fn with_flags(flags: DecoderFlags) -> Self {
        Self {
            buf: Vec::new(),
            flags,
        }
    }

    /// Appends a chunk of raw input.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Whether bytes are held back awaiting more input.
    pub fn has_pending(&self) -> bool {
        !self.buf.is_empty()
    }

    /// Decodes the next event out of the buffered input. `more` says
    /// whether further input may still arrive; see [`decode`](self::decode).
    ///
    /// `None` means the buffered input is exhausted — either empty, or
    /// (when `more` is true) a held-back tail that needs more input;
    /// distinguish via [`has_pending`](Self::has_pending).
    pub fn decode(&mut self, more: bool) -> Option<Event> {
        let mut consumed = 0;
        let mut out = None;
        loop {
            match decode(&self.buf[consumed..], self.flags, more) {
                Decoded::Event { len, event } => {
                    consumed += len;
                    out = Some(event);
                    break;
                }
                // The zero guard protects against a stalled contract
                // violation, same as in `Events`.
                Decoded::Consumed { len } if len > 0 => consumed += len,
                Decoded::Consumed { .. } | Decoded::Incomplete => break,
            }
        }
        self.buf.drain(..consumed);
        out
    }
}

pub trait DecodeExt {
    fn events(&self) -> (usize, Option<Event>);
    fn events_with(&self, flags: DecoderFlags) -> (usize, Option<Event>);
}

impl<T: AsRef<[u8]>> DecodeExt for T {
    fn events(&self) -> (usize, Option<Event>) {
        events(self.as_ref())
    }
    fn events_with(&self, flags: DecoderFlags) -> (usize, Option<Event>) {
        events_with(self.as_ref(), flags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PointerButton, PointerEvent, PointerKind};
    use crate::{ScrollButton, ScrollEvent, ScrollKind};
    use geometry::{Point, Size};

    /// Decodes the whole buffer, asserting the decoder always makes
    /// progress. `None` results (unknown/ignored sequences) are dropped.
    fn decode_all(input: &[u8]) -> Vec<Event> {
        Events::new(input).collect::<Vec<_>>()
    }

    fn decode_one(input: &[u8]) -> Event {
        input.events().1.unwrap()
    }

    #[test]
    fn text_and_controls() {
        let code = Code::Char('a');
        assert_eq!(decode_one(b"a"), KeyEvent::Down(code));
        // Upper case letters decode as lower case + shift.
        let code = Code::Char('a');
        let meta = Meta::Shift;
        assert_eq!(decode_one(b"A"), (KeyEvent::Down(code).with_meta(meta)));
        let code = Code::Char('a');
        let meta = Meta::Ctrl;
        assert_eq!(decode_one(b"\x01"), (KeyEvent::Down(code).with_meta(meta)));
        let code = Code::Space;
        let meta = Meta::Ctrl;
        assert_eq!(decode_one(b"\x00"), (KeyEvent::Down(code).with_meta(meta)));
        let code1 = Code::Space;
        assert_eq!(decode_one(b" "), KeyEvent::Down(code1));
        let code1 = Code::Enter;
        assert_eq!(decode_one(b"\r"), KeyEvent::Down(code1));
        let code1 = Code::Tab;
        assert_eq!(decode_one(b"\t"), KeyEvent::Down(code1));
        let code1 = Code::Backspace;
        assert_eq!(decode_one(b"\x7f"), KeyEvent::Down(code1));
        // Lone ESC is the Escape key.
        let code1 = Code::Escape;
        assert_eq!(decode_one(b"\x1b"), KeyEvent::Down(code1));
        // C1 control codes decode as Ctrl+Alt+<code - 0x40>.
        let code = Code::Char('@');
        let meta = Meta::Ctrl | Meta::Alt;
        assert_eq!(
            decode_one(b"\x80"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
    }

    #[test]
    fn utf8() {
        let code = Code::Char('é');
        assert_eq!(decode_one("é".as_bytes()), KeyEvent::Down(code));
        let code = Code::Char('👍');
        assert_eq!(decode_one("👍".as_bytes()), KeyEvent::Down(code));
        // Multi-codepoint graphemes decode as a single extended key.
        let flag = "🇩🇪";
        let code = Code::Extended(flag.into());
        assert_eq!(decode_one(flag.as_bytes()), KeyEvent::Down(code));
        // An invalid byte is consumed without producing an event.
        let code = Code::Char('a');
        assert_eq!(decode_all(b"\xffa"), vec![KeyEvent::Down(code)]);
    }

    #[test]
    fn alt_prefix() {
        let code = Code::Char('a');
        let meta = Meta::Alt;
        assert_eq!(
            decode_one(b"\x1ba"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
        let code = Code::Enter;
        let meta = Meta::Alt;
        assert_eq!(
            decode_one(b"\x1b\r"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
    }

    #[test]
    fn csi_keys() {
        let code = Code::Up;
        assert_eq!(decode_one(b"\x1b[A"), KeyEvent::Down(code));
        let code = Code::Left;
        assert_eq!(decode_one(b"\x1b[D"), KeyEvent::Down(code));
        // CSI 1 ; <1 + mods> <cmd>
        let code = Code::Up;
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[1;5A"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
        let code = Code::Right;
        let meta = Meta::Shift;
        assert_eq!(
            decode_one(b"\x1b[1;2C"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
        let code = Code::Tab;
        let meta = Meta::Shift;
        assert_eq!(
            decode_one(b"\x1b[Z"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
        let code1 = Code::Home;
        assert_eq!(decode_one(b"\x1b[H"), KeyEvent::Down(code1));
        // Legacy ~ function keys.
        let code1 = Code::F(1);
        assert_eq!(decode_one(b"\x1b[11~"), KeyEvent::Down(code1));
        let code1 = Code::F(12);
        assert_eq!(decode_one(b"\x1b[24~"), KeyEvent::Down(code1));
        let code = Code::Delete;
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[3;5~"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
        // Modified F3 (ambiguous with a cursor position report on row 1).
        let code = Code::F(3);
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[1;5R"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
        // SS3 function keys.
        let code1 = Code::F(1);
        assert_eq!(decode_one(b"\x1bOP"), KeyEvent::Down(code1));
        let code1 = Code::Keypad(KeypadCode::Enter);
        assert_eq!(decode_one(b"\x1bOM"), KeyEvent::Down(code1));
    }

    #[test]
    fn kitty_keyboard() {
        // CSI u / fixterms: codepoint ; 1 + modifiers.
        let code = Code::Char('a');
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[97;5u"),
            Event::Key(KeyEvent::Down(code).with_meta(meta))
        );
        // Event types: repeat and release.
        assert_eq!(
            decode_one(b"\x1b[97;1:2u"),
            Event::Key(KeyEvent {
                code: Code::Char('a'),
                kind: KeyKind::Down,
                meta: Meta::empty(),
                repeat: true,
            })
        );
        assert_eq!(
            decode_one(b"\x1b[97;1:3u"),
            Event::Key(KeyEvent {
                code: Code::Char('a'),
                kind: KeyKind::Up,
                meta: Meta::empty(),
                repeat: false,
            })
        );
        // Functional keys and release extension on legacy sequences.
        let code1 = Code::Modifier(ModifierCode::LeftShift);
        assert_eq!(decode_one(b"\x1b[57441u"), KeyEvent::Down(code1));
        assert_eq!(
            decode_one(b"\x1b[1;1:3A"),
            Event::Key(KeyEvent {
                code: Code::Up,
                kind: KeyKind::Up,
                meta: Meta::empty(),
                repeat: false,
            })
        );
    }

    #[test]
    fn mouse() {
        // SGR press/release/motion.
        assert_eq!(
            decode_one(b"\x1b[<0;10;5M"),
            Event::Pointer(PointerEvent {
                button: PointerButton::Left,
                kind: PointerKind::Down,
                meta: Meta::empty(),
                position: Point::new(9, 4),
            })
        );
        assert_eq!(
            decode_one(b"\x1b[<0;10;5m"),
            Event::Pointer(PointerEvent {
                button: PointerButton::Left,
                kind: PointerKind::Up,
                meta: Meta::empty(),
                position: Point::new(9, 4),
            })
        );
        assert_eq!(
            decode_one(b"\x1b[<35;2;3M"),
            Event::Pointer(PointerEvent {
                button: PointerButton::None,
                kind: PointerKind::Move,
                meta: Meta::empty(),
                position: Point::new(1, 2),
            })
        );
        // SGR wheel.
        assert_eq!(
            decode_one(b"\x1b[<64;1;1M"),
            Event::Scroll(ScrollEvent {
                button: ScrollButton::Up,
                kind: ScrollKind::Move,
                meta: Meta::empty(),
                position: Point::new(0, 0),
            })
        );
        // X10: CSI M Cb Cx Cy with a +32 offset on every payload byte.
        assert_eq!(
            decode_one(b"\x1b[M\x20\x21\x21"),
            Event::Pointer(PointerEvent {
                button: PointerButton::Left,
                kind: PointerKind::Down,
                meta: Meta::empty(),
                position: Point::new(0, 0),
            })
        );
        assert_eq!(
            decode_one(b"\x1b[M\x23\x21\x21"),
            Event::Pointer(PointerEvent {
                button: PointerButton::None,
                kind: PointerKind::Up,
                meta: Meta::empty(),
                position: Point::new(0, 0),
            })
        );
    }

    #[test]
    fn terminal_reports() {
        assert_eq!(decode_one(b"\x1b[I"), Event::Focus);
        assert_eq!(decode_one(b"\x1b[O"), Event::Blur);
        assert_eq!(
            decode_one(b"\x1b[?997;1n"),
            Event::ColorScheme(ColorScheme::Dark)
        );
        assert_eq!(
            decode_one(b"\x1b[?997;2n"),
            Event::ColorScheme(ColorScheme::Light)
        );
        // Window size in cells.
        assert_eq!(
            decode_one(b"\x1b[8;24;80t"),
            Event::Resize(Size::new(80, 24))
        );
        // In-band size report (pixel part dropped).
        assert_eq!(
            decode_one(b"\x1b[48;24;80;480;1600t"),
            Event::Resize(Size::new(80, 24))
        );
    }

    #[test]
    fn consumed_without_event() {
        // Sequences we recognize but have no Event variant for are consumed
        // whole, not decoded as keys.
        assert!(decode_all(b"\x1b[200~").is_empty()); // paste start
        assert!(decode_all(b"\x1b[?1;2c").is_empty()); // DA1
        assert!(decode_all(b"\x1b[10;20R").is_empty()); // CPR off row 1
        assert!(decode_all(b"\x1b]11;rgb:1e1e/2e2e/3e3e\x1b\\").is_empty()); // OSC 11
        assert!(decode_all(b"\x1bP>|kitty(0.32.2)\x1b\\").is_empty()); // XTVersion
        // ... and decoding resumes cleanly right after them.
        let code = Code::Char('x');
        assert_eq!(decode_all(b"\x1b[201~x"), vec![KeyEvent::Down(code)]);
    }

    /// Feeds `input` to a streaming [`Decoder`] one byte at a time,
    /// draining with `more = true` after every byte, then flushes the
    /// tail with `more = false`. Split-anywhere must decode the same as
    /// one batch.
    fn decode_streaming(input: &[u8]) -> Vec<Event> {
        let mut decoder = Decoder::new();
        let mut out = Vec::new();
        for byte in input {
            decoder.feed(&[*byte]);
            while let Some(event) = decoder.decode(true) {
                out.push(event);
            }
        }
        while let Some(event) = decoder.decode(false) {
            out.push(event);
        }
        out
    }

    #[test]
    fn streaming_matches_batch() {
        for input in [
            b"a\x1b[Ab".as_slice(),
            b"\x1b[1;5C",                          // ctrl+right
            "肏字x".as_bytes(),                    // multi-byte UTF-8
            b"\x1b[<0;33;44M",                     // SGR mouse
            b"\x1b[M #!",                          // X10 mouse (raw payload)
            b"\x1bOP",                             // SS3 F1
            b"\x1b]11;rgb:1e1e/2e2e/3e3e\x1b\\x",  // dropped OSC reply + key
            b"\x1bP>|kitty(0.32.2)\x1b\\x",        // dropped DCS reply + key
            b"\x1b[200~hi\x1b[201~",               // paste markers
            b"\x1bx",                              // alt+x
            b"\x1b\x1b",                           // alt+escape
        ] {
            assert_eq!(
                decode_streaming(input),
                decode_all(input),
                "input: {input:?}"
            );
        }
    }

    #[test]
    fn streaming_splits_clusters_at_codepoints() {
        // Codepoint splits heal (each char is held until complete), but a
        // multi-codepoint grapheme split across reads is reported in
        // pieces — the trade-off documented in `parse_utf8`: batch mode
        // sees Extended("🇩🇪"), streaming sees the two halves.
        let flag = "🇩🇪".as_bytes(); // two 4-byte regional indicators
        assert_eq!(
            decode_all(flag),
            vec![KeyEvent::Down(Code::Extended("🇩🇪".into()))]
        );
        assert_eq!(
            decode_streaming(flag),
            vec![
                Event::Key(KeyEvent::Down(Code::Char('🇩'))),
                Event::Key(KeyEvent::Down(Code::Char('🇪'))),
            ]
        );
    }

    #[test]
    fn streaming_holds_back_ambiguous_tails() {
        // A lone ESC is only the Escape key once no more input can come.
        let mut decoder = Decoder::new();
        decoder.feed(b"\x1b");
        assert_eq!(decoder.decode(true), None);
        assert!(decoder.has_pending());
        assert_eq!(
            decoder.decode(false),
            Some(Event::Key(KeyEvent::Down(Code::Escape)))
        );
        assert!(!decoder.has_pending());

        // `ESC [` flushed as final input is alt+[, same as the batch API.
        decoder.feed(b"\x1b[");
        assert_eq!(decoder.decode(true), None);
        assert_eq!(
            decoder.decode(false),
            Some(Event::Key(
                KeyEvent::Down(Code::Char('[')).with_meta(Meta::Alt)
            ))
        );
    }
}
