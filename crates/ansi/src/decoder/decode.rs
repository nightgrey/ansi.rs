use crate::Control::{APC, CSI, DCS, DEL, ESC, OSC, PM, SOS, SS3, US};
use crate::decoder::core::{
    parse_apc, parse_control, parse_csi, parse_dcs, parse_osc, parse_ss3, parse_st_terminated,
    parse_utf8,
};
use crate::{Event, WithMeta, Key, KeyEvent, KeyEventKind, Meta};
use utils::{Incremental, bitflags};

/// Decodes one event from the front of `buf`.
///
/// `more` says whether further input may still arrive — a streaming read
/// can split an escape sequence (or a code point) across chunks. While it
/// is true, a buffer ending mid-sequence yields [`Incremental::Incomplete`]
/// rather than a guess; with `more = false` the tail is decoded eagerly
/// (a lone ESC is the Escape key, `ESC [` is alt+[), matching
/// [`events_with`].
#[must_use]
pub fn decode(buf: &[u8], options: DecoderOptions, more: bool) -> Incremental<Event> {
    if buf.is_empty() {
        return Incremental::Advance(0);
    }

    match buf[0] {
        ESC => {
            if buf.len() == 1 {
                if more {
                    // More input may turn this into an escape sequence
                    // or an alt-chord.
                    return Incremental::Advance(0);
                }
                // Escape key
                return Incremental::Ok(Event::Key(KeyEvent::Down(Key::Escape)), 1);
            }

            match buf[1] {
                b'O' => parse_ss3(buf, options, more), // Esc-prefixed SS3
                b'P' => parse_dcs(buf, options, more), // Esc-prefixed DCS
                b'[' => parse_csi(buf, options, more), // Esc-prefixed CSI
                b']' => parse_osc(buf, options, more), // Esc-prefixed OSC
                b'_' => parse_apc(buf, options, more), // Esc-prefixed APC
                b'^' => parse_st_terminated(buf, PM, b'^', None, more),
                b'X' => parse_st_terminated(buf, SOS, b'X', None, more),
                _ => {
                    let decoded = decode(&buf[1..], options, more);

                    let progress = decoded.progress();

                    if let Some(Event::Key(mut key_event)) = decoded.ok()
                        && key_event.kind == KeyEventKind::Down
                    {
                        key_event.meta |= Meta::Alt;
                        return Incremental::Ok(Event::Key(key_event), progress + 1);
                    }

                    if progress == 0 {
                        return Incremental::Advance(0);
                    }

                    // Not a key sequence, nor an alt modified key
                    // sequence. In that case, just report a single escape
                    // key.
                    Incremental::Ok(Event::Key(KeyEvent::Down(Key::Escape)), 1)
                }
            }
        }
        SS3 => parse_ss3(buf, options, more),
        DCS => parse_dcs(buf, options, more),
        CSI => parse_csi(buf, options, more),
        OSC => parse_osc(buf, options, more),
        APC => parse_apc(buf, options, more),
        PM => parse_st_terminated(buf, crate::Control::PM, b'^', None, more),
        SOS => parse_st_terminated(buf, crate::Control::SOS, b'X', None, more),
        b => {
            if b <= US || b == DEL || b == b' ' {
                Incremental::Ok(parse_control(b, options), 1)
            } else if b < DEL {
                // Printable ASCII (0x21..=0x7E): the overwhelmingly common
                // case. Build the key directly, skipping the UTF-8
                // validation + grapheme machinery in `parse_utf8`.
                let mut k = KeyEvent::Down(Key::Char(b as char));
                if b.is_ascii_uppercase() {
                    // Upper case letters decode as lower case + shift.
                    k.key = Key::Char((b | 0x20) as char);
                    k.meta |= Meta::Shift;
                }
                Incremental::Ok(Event::Key(k), 1)
            } else if (0x80..=0x9F).contains(&b) {
                // C1 control code. UTF-8 never starts with a C1 control
                // code; encode these as Ctrl+Alt+<code - 0x40>.
                let key = Key::Char((b - 0x40) as char);
                Incremental::Ok(
                    Event::Key(KeyEvent::Down(key).and(Meta::Ctrl | Meta::Alt)),
                    1,
                )
            } else {
                parse_utf8(buf, options, more)
            }
        }
    }
}

bitflags!(pub struct DecoderOptions(u8) {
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
    fn decode(&self) -> Incremental<Event>;
}

impl<T: AsRef<[u8]>> DecodeExt for T {
    fn decode(&self) -> Incremental<Event> {
        decode(self.as_ref(), DecoderOptions::None, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::Decoding;
    use crate::{ColorScheme, Decoder, WithMeta, Key, KeyEvent, KeyEventKind, Meta, ModifierKey, NumpadKey, PoinerEventKind, PointerButton, PointerEvent, Sequence, SequenceLike, CsiSequence, Parameters, Intermediates, Final, Prefix};
    use crate::{ScrollButton, ScrollEvent, ScrollEventKind};
    use geometry::{Point, Size};

    /// Decodes the whole buffer, asserting the decoder always makes
    /// progress. `None` results (unknown/ignored sequences) are dropped.
    fn decode_all(input: &[u8]) -> Vec<Event> {
        Decoding::new(input).collect::<Vec<_>>()
    }

    fn decode_one(input: &[u8]) -> Event {
        match input.decode() {
            Incremental::Ok(event, _) => event,
            _ => panic!("no event"),
        }
    }

    #[test]
    fn urxvt() {
        assert_eq!(
            decode_one(b"\x1b[14$"),
            Event::Key(KeyEvent::Down(Key::F(4)).and(Meta::Shift))
        );
    }
    #[test]
    fn text_and_controls() {
        let code = Key::Char('a');
        assert_eq!(decode_one(b"a"), KeyEvent::Down(code));
        // Upper case letters decode as lower case + shift.
        let code = Key::Char('a');
        let meta = Meta::Shift;
        assert_eq!(decode_one(b"A"), (KeyEvent::Down(code).and(meta)));
        let code = Key::Char('a');
        let meta = Meta::Ctrl;
        assert_eq!(decode_one(b"\x01"), (KeyEvent::Down(code).and(meta)));
        let code = Key::Space;
        let meta = Meta::Ctrl;
        assert_eq!(decode_one(b"\x00"), (KeyEvent::Down(code).and(meta)));
        let code1 = Key::Space;
        assert_eq!(decode_one(b" "), KeyEvent::Down(code1));
        let code1 = Key::Enter;
        assert_eq!(decode_one(b"\r"), KeyEvent::Down(code1));
        let code1 = Key::Tab;
        assert_eq!(decode_one(b"\t"), KeyEvent::Down(code1));
        let code1 = Key::Backspace;
        assert_eq!(decode_one(b"\x7f"), KeyEvent::Down(code1));
        // Lone ESC is the Escape key.
        let code1 = Key::Escape;
        assert_eq!(decode_one(b"\x1b"), KeyEvent::Down(code1));
        // C1 control codes decode as Ctrl+Alt+<code - 0x40>.
        let code = Key::Char('@');
        let meta = Meta::Ctrl | Meta::Alt;
        assert_eq!(
            decode_one(b"\x80"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
    }

    #[test]
    fn utf8() {
        let code = Key::Char('é');
        assert_eq!(decode_one("é".as_bytes()), KeyEvent::Down(code));
        let code = Key::Char('👍');
        assert_eq!(decode_one("👍".as_bytes()), KeyEvent::Down(code));
        // Multi-codepoint graphemes decode as a single extended key.
        let flag = "🇩🇪";
        let code = Key::Extended(flag.into());
        assert_eq!(decode_one(flag.as_bytes()), KeyEvent::Down(code));
        // An invalid byte is consumed without producing an event.
        let code = Key::Char('a');
        assert_eq!(
            decode_all(b"\xffa"),
            vec![Event::Unknown, Event::Key(KeyEvent::Down(code))]
        );
    }

    #[test]
    fn alt_prefix() {
        let code = Key::Char('a');
        let meta = Meta::Alt;
        assert_eq!(
            decode_one(b"\x1ba"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
        let code = Key::Enter;
        let meta = Meta::Alt;
        assert_eq!(
            decode_one(b"\x1b\r"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
    }

    #[test]
    fn csi_keys() {
        let code = Key::Up;
        assert_eq!(decode_one(b"\x1b[A"), KeyEvent::Down(code));
        let code = Key::Left;
        assert_eq!(decode_one(b"\x1b[D"), KeyEvent::Down(code));
        // CSI 1 ; <1 + mods> <cmd>
        let code = Key::Up;
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[1;5A"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
        let code = Key::Right;
        let meta = Meta::Shift;
        assert_eq!(
            decode_one(b"\x1b[1;2C"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
        let code = Key::Tab;
        let meta = Meta::Shift;
        assert_eq!(
            decode_one(b"\x1b[Z"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
        let code1 = Key::Home;
        assert_eq!(decode_one(b"\x1b[H"), KeyEvent::Down(code1));
        // Legacy ~ function keys.
        let code1 = Key::F(1);
        assert_eq!(decode_one(b"\x1b[11~"), KeyEvent::Down(code1));
        let code1 = Key::F(12);
        assert_eq!(decode_one(b"\x1b[24~"), KeyEvent::Down(code1));
        let code = Key::Delete;
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[3;5~"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
        // Modified F3 (ambiguous with a cursor position report on row 1).
        let code = Key::F(3);
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[1;5R"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
        // SS3 function keys.
        let code1 = Key::F(1);
        assert_eq!(decode_one(b"\x1bOP"), KeyEvent::Down(code1));
        let code1 = Key::Keypad(NumpadKey::Enter);
        assert_eq!(decode_one(b"\x1bOM"), KeyEvent::Down(code1));
    }

    #[test]
    fn kitty_keyboard() {
        // CSI u / fixterms: codepoint ; 1 + modifiers.
        let code = Key::Char('a');
        let meta = Meta::Ctrl;
        assert_eq!(
            decode_one(b"\x1b[97;5u"),
            Event::Key(KeyEvent::Down(code).and(meta))
        );
        // Event types: repeat and release.
        assert_eq!(
            decode_one(b"\x1b[97;1:2u"),
            Event::Key(KeyEvent {
                key: Key::Char('a'),
                kind: KeyEventKind::Down,
                meta: Meta::empty(),
                repeat: true,
            })
        );
        assert_eq!(
            decode_one(b"\x1b[97;1:3u"),
            Event::Key(KeyEvent {
                key: Key::Char('a'),
                kind: KeyEventKind::Up,
                meta: Meta::empty(),
                repeat: false,
            })
        );
        // Functional keys and release extension on legacy sequences.
        let code1 = Key::Modifier(ModifierKey::Shift);
        assert_eq!(decode_one(b"\x1b[57441u"), KeyEvent::Down(code1));
        assert_eq!(
            decode_one(b"\x1b[1;1:3A"),
            Event::Key(KeyEvent {
                key: Key::Up,
                kind: KeyEventKind::Up,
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
                kind: PoinerEventKind::Down,
                meta: Meta::empty(),
                position: Point::new(9, 4),
            })
        );
        assert_eq!(
            decode_one(b"\x1b[<0;10;5m"),
            Event::Pointer(PointerEvent {
                button: PointerButton::Left,
                kind: PoinerEventKind::Up,
                meta: Meta::empty(),
                position: Point::new(9, 4),
            })
        );
        assert_eq!(
            decode_one(b"\x1b[<35;2;3M"),
            Event::Pointer(PointerEvent {
                button: PointerButton::None,
                kind: PoinerEventKind::Move,
                meta: Meta::empty(),
                position: Point::new(1, 2),
            })
        );
        // SGR wheel.
        assert_eq!(
            decode_one(b"\x1b[<64;1;1M"),
            Event::Scroll(ScrollEvent {
                button: ScrollButton::Up,
                kind: ScrollEventKind::Move,
                meta: Meta::empty(),
                position: Point::new(0, 0),
            })
        );
        // X10: CSI M Cb Cx Cy with a +32 offset on every payload byte.
        assert_eq!(
            decode_one(b"\x1b[M\x20\x21\x21"),
            Event::Pointer(PointerEvent {
                button: PointerButton::Left,
                kind: PoinerEventKind::Down,
                meta: Meta::empty(),
                position: Point::new(0, 0),
            })
        );
        assert_eq!(
            decode_one(b"\x1b[M\x23\x21\x21"),
            Event::Pointer(PointerEvent {
                button: PointerButton::None,
                kind: PoinerEventKind::Up,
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
    fn other() {
        // Sequences we recognize but have no Event variant for are consumed
        // whole, not decoded as keys.
        assert!(decode_one(b"\x1b[200~").is_other()); // paste start
        assert!(decode_one(b"\x1b[?1;2c").is_other()); // DA1
        assert!(decode_one(b"\x1b[10;20R").is_other()); // CPR off row 1
        assert!(decode_one(b"\x1b]11;rgb:1e1e/2e2e/3e3e\x1b\\").is_other()); // OSC 11
        assert!(decode_one(b"\x1bP>|kitty(0.32.2)\x1b\\").is_other()); // XTVersion
        // ... and decoding resumes cleanly right after them.

        let more = decode_all(b"\x1b[201~x");

        assert_eq!(
            more[0],
            Event::Other(Sequence::Csi(CsiSequence { prefix: Prefix::None, params: Parameters::from_iter([201]), intermediates: Intermediates::empty(), final_char: Final::new('~') }))
        );
        assert_eq!(
            more[1],
            Event::Keydown('x')
        );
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
            b"\x1b[1;5C",                         // ctrl+right
            "肏字x".as_bytes(),                   // multi-byte UTF-8
            b"\x1b[<0;33;44M",                    // SGR mouse
            b"\x1b[M #!",                         // X10 mouse (raw payload)
            b"\x1bOP",                            // SS3 F1
            b"\x1b]11;rgb:1e1e/2e2e/3e3e\x1b\\x", // dropped OSC reply + key
            b"\x1bP>|kitty(0.32.2)\x1b\\x",       // dropped DCS reply + key
            b"\x1b[200~hi\x1b[201~",              // paste markers
            b"\x1bx",                             // alt+x
            b"\x1b\x1b",                          // alt+escape
        ] {
            assert_eq!(
                decode_streaming(input),
                decode_all(input),
                "input: {input:?}",
                input = std::str::from_utf8(input),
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
            vec![KeyEvent::Down(Key::Extended("🇩🇪".into()))]
        );
        assert_eq!(
            decode_streaming(flag),
            vec![
                Event::Key(KeyEvent::Down(Key::Char('🇩'))),
                Event::Key(KeyEvent::Down(Key::Char('🇪'))),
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
            Some(Event::Key(KeyEvent::Down(Key::Escape)))
        );
        assert!(!decoder.has_pending());

        // `ESC [` flushed as final input is alt+[, same as the batch API.
        decoder.feed(b"\x1b[");
        assert_eq!(decoder.decode(true), None);
        assert_eq!(
            decoder.decode(false),
            Some(Event::Key(KeyEvent::Down(Key::Char('[')).and(Meta::Alt)))
        );
    }
}
