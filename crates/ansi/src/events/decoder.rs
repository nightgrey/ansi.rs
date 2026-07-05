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
//! The same "consume, no event" shape covers unknown and truncated
//! sequences. For a future `Events<R: Read>` iterator, the truncation paths
//! (the `(i, unknown(..))` returns right after an end-of-buffer check) want
//! to become an explicit `Incomplete` outcome instead, plus a "more input
//! may reinterpret this" flag for the lone-ESC case.
//!
//! Omitted from the reference: `UseTerminfo` and everything Windows/Win32
//! (`CSI _` input mode, control-key-state translation), and all `text`
//! synthesis — [`KeyEvent`] carries no text.

use std::io::Read;
use std::iter::FusedIterator;
use crate::Control::*;
use crate::events::Event;
use crate::events::{KeyEvent, KeyKind};
use super::*;

/// A borrowing [`Iterator`] over the [`Event`]s decoded from a byte buffer.
///
/// Construct with [`Events::new`]
///
/// ```
/// # use ansi::events::*;
/// use ansi::events::events::event::Event;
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
    if buf.is_empty() {
        return (0, None);
    }

    match buf[0] {
        ESC => {
            if buf.len() == 1 {
                // Escape key
                return (1, Some(Event::Key(KeyEvent::Down(Code::Escape))));
            }

            match buf[1] {
                b'O' => parse_ss3(buf, flags), // Esc-prefixed SS3
                b'P' => parse_dcs(buf, flags), // Esc-prefixed DCS
                b'[' => parse_csi(buf, flags), // Esc-prefixed CSI
                b']' => parse_osc(buf, flags), // Esc-prefixed OSC
                b'_' => parse_apc(buf, flags), // Esc-prefixed APC
                b'^' => parse_st_terminated(PM, b'^', None, buf, flags),
                b'X' => parse_st_terminated(SOS, b'X', None, buf, flags),
                _ => {
                    let (n, event) = events_with(&buf[1..], flags);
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
        SS3 => parse_ss3(buf, flags),
        DCS => parse_dcs(buf, flags),
        CSI => parse_csi(buf, flags),
        OSC => parse_osc(buf, flags),
        APC => parse_apc(buf, flags),
        PM => parse_st_terminated(PM, b'^', None, buf, flags),
        SOS => parse_st_terminated(SOS, b'X', None, buf, flags),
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
                parse_utf8(buf, flags)
            }
        }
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
    use geometry::{Point, Size};
    use crate::{PointerButton, PointerEvent, PointerKind};
    use crate::{ScrollButton, ScrollEvent, ScrollKind};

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
}
