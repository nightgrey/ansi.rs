use crate::Control::{CSI, ESC};
use crate::decoder::core::{parse_xterm_meta, sgr_mouse_fast};
use crate::decoder::{
    DecoderOptions, parse_kitty_key, parse_kitty_key_ext, parse_legacy_key, parse_sgr_mouse,
    parse_x10_mouse, parse_xterm_modify_other_keys, sequence, unknown_csi,
};
use crate::events::{ColorScheme, Event, WithMeta, Key, KeyEvent, Meta};
use crate::{
    Accumulating, CsiSequence, Intermediates, Parameterized, ParametersArray, Sequence,
};
use geometry::Size;
use utils::Incremental;

pub fn parse_csi(b: &[u8], flags: DecoderOptions, more: bool) -> Incremental<Event> {
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full CSI sequence.
            return Incremental::Advance(0);
        }
        // Shortcut if this is an alt+[ key.
        return Incremental::Ok(
            Event::Key(KeyEvent::Down(Key::Char(b[1] as char)).and(Meta::Alt)),
            2,
        );
    }

    // Fast path for SGR mouse reports (`CSI < Cb ; Cx ; Cy M/m`) — the
    // highest-frequency terminal input. Compute the intro length the same way
    // `scan` does, and if a `<` private marker follows, try the direct
    // integer parser; anything it declines falls through to the general path.
    let mut intro = 0;
    if b[0] == CSI || b[0] == ESC {
        intro += 1;
    }
    if intro < b.len() && b[intro - 1] == ESC && b[intro] == b'[' {
        intro += 1;
    }
    if b.get(intro) == Some(&b'<')
        && let Some(result) = sgr_mouse_fast(b, intro, more) {
            return result;
        }

    let mut accumulator = Accumulating::new(ParametersArray::<32>::new());
    let (sequence, i) = match sequence(b, more, &mut accumulator) {
        Incremental::Advance(len) => return Incremental::Advance(len),
        Incremental::Ok(sequence, len) => (sequence, len),
    };

    let params = accumulator.into_inner();

    // (prefix, intermediate, final). Arms yield `None` to fall through to
    // an unknown sequence (the reference decoder's `break`).
    let event: Option<Event> = match (
        sequence.prefix.to_u8(),
        sequence.intermediate.to_u8(),
        sequence.final_char.to_u8(),
    ) {
        // Report Mode (DECRPM) — DEC mode.
        // @RESTORE(Event::ModeReport):
        #[cfg(any())]
        (b'?', b'$', b'y') => 'arm: {
            let Some(mode) = params.main(0) else {
                break 'arm None;
            };
            let value = params.main_or(1, 0);
            Some(Event::ModeReport {
                mode: Mode::Dec(mode),
                value,
            })
        }
        // Primary Device Attributes.
        // @RESTORE(Event::PrimaryDeviceAttributes):
        #[cfg(any())]
        (b'?', 0, b'c') => Some(parse_primary_dev_attrs(params)),
        // Secondary Device Attributes.
        // @RESTORE(Event::SecondaryDeviceAttributes):
        #[cfg(any())]
        (b'>', 0, b'c') => Some(parse_secondary_dev_attrs(params)),
        // Kitty keyboard enhancement flags query reply.
        // @RESTORE(Event::KeyEnhancements):
        #[cfg(any())]
        (b'?', 0, b'u') => {
            let flags = params.main(0).map_or(-1, i32::from);
            Some(Event::KeyEnhancements(flags))
        }
        // DECXCPR cursor position report. This report may include a
        // third parameter for the page number, which we don't need.
        // @RESTORE(Event::CursorPosition):
        #[cfg(any())]
        (b'?', 0, b'R') => 'arm: {
            let row = params.main_or(0, 1);
            let Some(col) = params.main(1) else {
                break 'arm None;
            };
            Some(Event::CursorPosition(Point::new(col - 1, row - 1)))
        }
        (b'<', 0, final_byte @ (b'm' | b'M')) => {
            // SGR mouse
            if params.count() == 3 {
                Some(parse_sgr_mouse(final_byte, params.as_params()))
            } else {
                None
            }
        }
        // XTerm modifyOtherKeys mode report.
        // @RESTORE(Event::ModifyOtherKeys):
        #[cfg(any())]
        (b'>', 0, b'm') => 'arm: {
            if params.main(0) != Some(4) {
                break 'arm None;
            }
            let Some(val) = params.main(1) else {
                break 'arm None;
            };
            Some(Event::ModifyOtherKeys(val as u8))
        }
        (b'?', 0, b'n') => 'arm: {
            // Light/dark color scheme report (CSI ? 997 ; 1/2 n)
            match (params.main(0), params.main(1)) {
                (Some(997), Some(1)) => Some(Event::ColorScheme(ColorScheme::Dark)),
                (Some(997), Some(2)) => Some(Event::ColorScheme(ColorScheme::Light)),
                _ => None,
            }
        }
        (0, 0, b'I') => Some(Event::Focus),
        (0, 0, b'O') => Some(Event::Blur),
        (0, 0, final_byte @ b'R') => 'arm: {
            // Cursor position report OR modified F3.
            if params.count() == 2 {
                let row = params.main_or(0, 1);
                let col = params.main_or(1, 1);
                // We cannot differentiate between a cursor position
                // report and CSI 1 ; <mod> R (modified F3) when the
                // cursor is on row 1. The reference reports both
                // (MultiEvent); with no cursor-position event defined we
                // report the F3 key and otherwise drop the report. For
                // an unambiguous report, use DECXCPR (CSI ? 6 n).
                // @RESTORE(Event::CursorPosition):
                // let m = Event::CursorPosition(Point::new(col - 1, row - 1));
                if row == 1 && col - 1 <= 0b1111 {
                    break 'arm Some(Event::Key(
                        KeyEvent::Down(Key::F(3)).and(parse_xterm_meta(col - 1)),
                    ));
                }
                break 'arm None;
            }

            if !params.is_empty() {
                break 'arm None;
            }

            // Unmodified F3 key (CSI R)
            parse_legacy_key(final_byte, params.as_params())
        }
        (0, 0, final_byte @ (b'a'..=b'd' | b'A'..=b'F' | b'H' | b'P'..=b'S' | b'Z')) => {
            parse_legacy_key(final_byte, params.as_params())
        }
        (0, 0, b'M') => {
            // X10 mouse encoding: CSI M followed by three raw payload
            // bytes (Cb Cx Cy).
            if i + 3 > b.len() {
                if more {
                    // Truncated: the payload may still arrive.
                    return Incremental::Advance(0);
                }
                return Incremental::Ok(unknown_csi(&b[..i]), i);
            }
            return Incremental::Ok(parse_x10_mouse(&b[i..i + 3]), i + 3);
        }
        // Report Mode (DECRPM) — ANSI mode.
        // @RESTORE(Event::ModeReport):
        #[cfg(any())]
        (0, b'$', b'y') => 'arm: {
            let Some(mode) = params.main(0) else {
                break 'arm None;
            };
            let value = params.main_or(1, 0);
            Some(Event::ModeReport {
                mode: Mode::Ansi(mode),
                value,
            })
        }
        (0, 0, b'u') => {
            // Kitty keyboard protocol & CSI u (fixterms)
            if params.is_empty() {
                return Incremental::Ok(unknown_csi(&b[..i]), i);
            }
            Some(parse_kitty_key(params.as_params()))
        }
        // NOTE: CSI _ (Win32 Input Mode) intentionally not supported.
        (0, final_byte @ b'$', 0) | (0, 0, final_byte @ (b'@' | b'^' | b'~')) => 'arm: {
            if params.is_empty() {
                break 'arm Some(unknown_csi(&b[..i]));
            }

            let param = params.main_or(0, 0);
            if final_byte == b'~' {
                match param {
                    27 => {
                        // XTerm modifyOtherKeys 2
                        if params.count() != 3 {
                            break 'arm Some(unknown_csi(&b[..i]));
                        }
                        break 'arm Some(parse_xterm_modify_other_keys(params.as_params()));
                    }
                    // Bracketed paste markers.
                    // @RESTORE(Event::Paste{Start,End}):
                    // 200 => break 'arm Some(Event::PasteStart),
                    // 201 => break 'arm Some(Event::PasteEnd),
                    200 | 201 => break 'arm None,
                    _ => {}
                }
            }

            let key = match param {
                1 if flags.contains(DecoderOptions::Find) => Key::Find,
                1 => Key::Home,
                2 => Key::Insert,
                3 => Key::Delete,
                4 if flags.contains(DecoderOptions::Select) => Key::Select,
                4 => Key::End,
                5 => Key::PageUp,
                6 => Key::PageDown,
                7 => Key::Home,
                8 => Key::End,
                11..=15 => Key::F(1 + (param - 11) as u8),
                17..=21 => Key::F(6 + (param - 17) as u8),
                23..=26 => Key::F(11 + (param - 23) as u8),
                28 | 29 => Key::F(15 + (param - 28) as u8),
                31..=34 => Key::F(17 + (param - 31) as u8),
                _ => break 'arm None,
            };
            let mut k = KeyEvent::Down(key);
            // Modifiers
            if let Some(m) = params.main(1) {
                k.meta |= parse_xterm_meta(m - 1);
            }

            // Handle URxvt weird keys.
            match final_byte {
                // Don't forget to handle Kitty keyboard protocol.
                b'~' => break 'arm Some(parse_kitty_key_ext(params.as_params(), k)),
                b'$' => {
                    k.meta |= Meta::Shift;
                    break 'arm Some(parse_kitty_key_ext(params.as_params(), k));
                }
                b'^' => k.meta |= Meta::Ctrl,
                b'@' => k.meta |= Meta::Ctrl | Meta::Shift,
                _ => {}
            }
            Some(Event::Key(k))
        }

        (0, 0, b't') => 'arm: {
            if params.is_empty() {
                break 'arm None;
            }
            let param = params.main_or(0, 0);

            match (param, params.count()) {
                // Report terminal window size in pixels.
                // @RESTORE(Event::PixelSize):
                #[cfg(any())]
                (4, 3) => {
                    let height = params.main_or(1, 0);
                    let width = params.main_or(2, 0);
                    break 'arm Some(Event::PixelSize(Size::new(width, height)));
                }
                // Report terminal character cell size.
                // @RESTORE(Event::CellSize):
                #[cfg(any())]
                (6, 3) => {
                    let height = params.main_or(1, 0);
                    let width = params.main_or(2, 0);
                    break 'arm Some(Event::CellSize(Size::new(width, height)));
                }
                (8, 3) => {
                    // Report terminal window size in cells.
                    let height = params.main_or(1, 0);
                    let width = params.main_or(2, 0);
                    break 'arm Some(Event::Resize(Size::new(width, height)));
                }
                (48, 5) => {
                    // In-band terminal size report: cells + pixels. The
                    // pixel part has no Event variant and is dropped.
                    // @RESTORE(Event::PixelSize): report both (Multi).
                    let cell_height = params.main_or(1, 0);
                    let cell_width = params.main_or(2, 0);
                    break 'arm Some(Event::Resize(Size::new(cell_width, cell_height)));
                }
                _ => {}
            }

            // Any other window operation.
            // @RESTORE(Event::WindowOp):
            // let args = params.groups_or(0).skip(1).map(|mut g| g.next().unwrap_or(0)).collect();
            // Some(Event::WindowOp { op: param, args })
            None
        }
        _ => None,
    };

    match event {
        Some(event) => Incremental::Ok(event, i),
        None => Incremental::Ok(
            Event::Other(Sequence::Csi(CsiSequence {
                params: params.into_parameters(),
                prefix: sequence.prefix,
                intermediates: Intermediates::from([sequence.intermediate]),
                final_char: sequence.final_char,
            })),
            i,
        ),
    }
}
