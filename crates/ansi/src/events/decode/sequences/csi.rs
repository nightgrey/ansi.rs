use crate::Control::*;
use crate::events::Event;
use crate::events::KeyEvent;
use crate::events::*;
use geometry::Size;

use crate::parser::State;

pub fn parse_csi(b: &[u8], flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full CSI sequence.
            return (0, None);
        }
        // Shortcut if this is an alt+[ key.
        return (
            2,
            Some(Event::Key(
                KeyEvent::Down(Key::Char(b[1] as char)).and(Meta::Alt),
            )),
        );
    }

    let mut i = 0;
    if b[i] == CSI || b[i] == ESC {
        i += 1;
    }
    if i < b.len() && b[i - 1] == ESC && b[i] == b'[' {
        i += 1;
    }

    // Initial (private marker) byte in the range 0x3C..=0x3F. The param
    // scan below consumes it, since it falls in the 0x30..=0x3F range.
    let mut prefix = 0u8;
    if i < b.len() && (b'<'..=b'?').contains(&b[i]) {
        prefix = b[i];
    }

    // Scan parameter bytes in the range 0x30..=0x3F.
    let (n, params) = Parameters::from_scan(&b[i..]);
    i += n;

    // Scan intermediate bytes in the range 0x20..=0x2F.
    let mut intermed = 0u8;
    while i < b.len() && (0x20..=0x2F).contains(&b[i]) {
        intermed = b[i];
        i += 1;
    }

    // Scan the final byte in the range 0x40..=0x7E.
    if i >= b.len() || !(0x40..=0x7E).contains(&b[i]) {
        if more && i >= b.len() {
            // Truncated: the final byte may still arrive.
            return (0, None);
        }
        // Special case for URxvt keys: CSI <number> $ is an invalid
        // sequence, but URxvt uses it for shift modified keys.
        if intermed == b'$' && i > 0 && b[i - 1] == b'$' {
            let mut buf = b[..i - 1].to_vec();
            buf.push(b'~');
            // The reconstructed buffer is complete by construction.
            let (n, ev) = parse_csi(&buf, flags, false);
            if let Some(Event::Key(mut k)) = ev {
                k.meta |= Meta::Shift;
                return (n, Some(Event::Key(k)));
            }
        }
        return (i, unknown(&b[..i]));
    }

    let final_byte = b[i];
    i += 1;

    let parameters = Params::new(&params);

    // (prefix, intermediate, final). Arms yield `None` to fall through to
    // an unknown sequence (the reference decoder's `break`).
    let event: Option<Event> = match (prefix, intermed, final_byte) {
        // Report Mode (DECRPM) — DEC mode.
        // @RESTORE(Event::ModeReport):
        #[cfg(any())]
        (b'?', b'$', b'y') => 'arm: {
            let Some(mode) = parameters.get_value(0) else {
                break 'arm None;
            };
            let value = parameters.get_or(1, 0) as u16;
            Some(Event::ModeReport {
                mode: Mode::Dec(mode),
                value,
            })
        }
        // Primary Device Attributes.
        // @RESTORE(Event::PrimaryDeviceAttributes):
        #[cfg(any())]
        (b'?', 0, b'c') => Some(parse_primary_dev_attrs(parameters)),
        // Secondary Device Attributes.
        // @RESTORE(Event::SecondaryDeviceAttributes):
        #[cfg(any())]
        (b'>', 0, b'c') => Some(parse_secondary_dev_attrs(parameters)),
        // Kitty keyboard enhancement flags query reply.
        // @RESTORE(Event::KeyEnhancements):
        #[cfg(any())]
        (b'?', 0, b'u') => {
            let flags = parameters.get_value(0).map_or(-1, i32::from);
            Some(Event::KeyEnhancements(flags))
        }
        // DECXCPR cursor position report. This report may include a
        // third parameter for the page number, which we don't need.
        // @RESTORE(Event::CursorPosition):
        #[cfg(any())]
        (b'?', 0, b'R') => 'arm: {
            let row = parameters.get_or(0, 1);
            let Some(col) = parameters.get(1).map(|p| p.get_or(1)) else {
                break 'arm None;
            };
            Some(Event::CursorPosition(Point::new(col - 1, row - 1)))
        }
        (b'<', 0, b'm' | b'M') => {
            // SGR mouse
            if parameters.len() == 3 {
                Some(parse_sgr_mouse(final_byte, parameters))
            } else {
                None
            }
        }
        // XTerm modifyOtherKeys mode report.
        // @RESTORE(Event::ModifyOtherKeys):
        #[cfg(any())]
        (b'>', 0, b'm') => 'arm: {
            if parameters.get(0).map(|p| p.get_or(0)) != Some(4) {
                break 'arm None;
            }
            let Some(val) = parameters.get_value(1) else {
                break 'arm None;
            };
            Some(Event::ModifyOtherKeys(val as u8))
        }
        (b'?', 0, b'n') => {
            // Light/dark color scheme report (CSI ? 997 ; 1/2 n)
            match (parameters.get_or_int(0, -1), parameters.get_or_int(1, -1)) {
                (997, 1) => Some(Event::ColorScheme(ColorScheme::Dark)),
                (997, 2) => Some(Event::ColorScheme(ColorScheme::Light)),
                _ => None,
            }
        }
        (0, 0, b'I') => Some(Event::Focus),
        (0, 0, b'O') => Some(Event::Blur),
        (0, 0, b'R') => 'arm: {
            // Cursor position report OR modified F3.
            if parameters.len() == 2 {
                let row = parameters.get_or(0, 1);
                let col = parameters.get_or(1, 1);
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
                        KeyEvent::Down(Key::F(3)).and(Meta::from_xterm(col - 1)),
                    ));
                }
                break 'arm None;
            }

            if !parameters.is_empty() {
                break 'arm None;
            }

            // Unmodified F3 key (CSI R)
            parse_legacy_key(final_byte, parameters)
        }
        (0, 0, b'a'..=b'd' | b'A'..=b'F' | b'H' | b'P'..=b'S' | b'Z') => {
            parse_legacy_key(final_byte, parameters)
        }
        (0, 0, b'M') => {
            // X10 mouse encoding: CSI M followed by three raw payload
            // bytes (Cb Cx Cy).
            if i + 3 > b.len() {
                if more {
                    // Truncated: the payload may still arrive.
                    return (0, None);
                }
                return (i, unknown_csi(&b[..i]));
            }
            return (i + 3, Some(parse_x10_mouse(&b[i..i + 3])));
        }
        // Report Mode (DECRPM) — ANSI mode.
        // @RESTORE(Event::ModeReport):
        #[cfg(any())]
        (0, b'$', b'y') => 'arm: {
            let Some(mode) = parameters.param(0, -1) else {
                break 'arm None;
            };
            if mode == -1 {
                break 'arm None;
            }
            let Some(value) = parameters.param(1, 0) else {
                break 'arm None;
            };
            Some(Event::ModeReport {
                mode: Mode::Ansi(mode as u16),
                value: value as u16,
            })
        }
        (0, 0, b'u') => {
            // Kitty keyboard protocol & CSI u (fixterms)
            if parameters.is_empty() {
                return (i, unknown_csi(&b[..i]));
            }
            Some(parse_kitty_key(parameters))
        }
        // NOTE: CSI _ (Win32 Input Mode) intentionally not supported.
        (0, 0, b'@' | b'^' | b'~') => 'arm: {
            if parameters.is_empty() {
                break 'arm unknown_csi(&b[..i]);
            }

            let param = parameters.get_or(0, 0);
            if final_byte == b'~' {
                match param {
                    27 => {
                        // XTerm modifyOtherKeys 2
                        if parameters.len() != 3 {
                            break 'arm unknown_csi(&b[..i]);
                        }
                        break 'arm Some(parse_xterm_modify_other_keys(parameters));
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
                1 if flags.contains(DecoderFlags::Find) => Key::Find,
                1 => Key::Home,
                2 => Key::Insert,
                3 => Key::Delete,
                4 if flags.contains(DecoderFlags::Select) => Key::Select,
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
            if let Some(m ) = parameters.get_value(1) {
                k.meta |= Meta::from_xterm(m - 1);
            }

            // Handle URxvt weird keys.
            match final_byte {
                // Don't forget to handle Kitty keyboard protocol.
                b'~' => break 'arm Some(parse_kitty_key_ext(parameters, k)),
                b'^' => k.meta |= Meta::Ctrl,
                b'@' => k.meta |= Meta::Ctrl | Meta::Shift,
                _ => {}
            }

            Some(Event::Key(k))
        }
        (0, 0, b't') => 'arm: {
            let Some(param) = parameters.get(0).map(|p| p.get_or(0)) else {
                break 'arm None;
            };

            match (param, parameters.len()) {
                // Report terminal window size in pixels.
                // @RESTORE(Event::PixelSize):
                #[cfg(any())]
                (4, 3) => {
                    let height = parameters.get_or(1, 0);
                    let width = parameters.get_or(2, 0);
                    break 'arm Some(Event::PixelSize(Size::new(width, height)));
                }
                // Report terminal character cell size.
                // @RESTORE(Event::CellSize):
                #[cfg(any())]
                (6, 3) => {
                    let height = parameters.get_or(1, 0);
                    let width = parameters.get_or(2, 0);
                    break 'arm Some(Event::CellSize(Size::new(width, height)));
                }
                (8, 3) => {
                    // Report terminal window size in cells.
                    let height = parameters.get_or(1, 0);
                    let width = parameters.get_or(2, 0);
                    break 'arm Some(Event::Resize(Size::new(width as u16, height as u16)));
                }
                (48, 5) => {
                    // In-band terminal size report: cells + pixels. The
                    // pixel part has no Event variant and is dropped.
                    // @RESTORE(Event::PixelSize): report both (Multi).
                    let cell_height = parameters.get_or(1, 0);
                    let cell_width = parameters.get_or(2, 0);
                    break 'arm Some(Event::Resize(Size::new(
                        cell_width as u16,
                        cell_height as u16,
                    )));
                }
                _ => {}
            }

            // Any other window operation.
            // @RESTORE(Event::WindowOp):
            // let args = pa.iter().skip(1).map(|p| p.get_or(0)).collect();
            // Some(Event::WindowOp { op: param, args })
            None
        }
        _ => None,
    };

    match event {
        Some(event) => (i, Some(event)),
        None => (i, unknown_csi(&b[..i])),
    }
}

pub fn parse_csi2(b: &[u8], flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    let state = State::Ground;

    if let Some(is_alt) = parse_maybe_alt(b, more) {
        return if is_alt {
            (2, Some(Event::Key(
                KeyEvent::Down(Key::Char(b[1] as char)).and(Meta::Alt),
            )))
        } else {
            (0, None)
        }
    }

    let mut i = 0;
    if b[i] == CSI || b[i] == ESC {
        i += 1;
    }
    if i < b.len() && b[i - 1] == ESC && b[i] == b'[' {
        i += 1;
    }

    // Initial (private marker) byte in the range 0x3C..=0x3F. The param
    // scan below consumes it, since it falls in the 0x30..=0x3F range.
    let mut prefix = 0u8;
    if i < b.len() && (b'<'..=b'?').contains(&b[i]) {
        prefix = b[i];
    }

    // Scan parameter bytes in the range 0x30..=0x3F.
    let (n, params) = Parameters::from_scan(&b[i..]);
    i += n;

    // Scan intermediate bytes in the range 0x20..=0x2F.
    let mut intermed = 0u8;
    while i < b.len() && (0x20..=0x2F).contains(&b[i]) {
        intermed = b[i];
        i += 1;
    }

    // Scan the final byte in the range 0x40..=0x7E.
    if i >= b.len() || !(0x40..=0x7E).contains(&b[i]) {
        if more && i >= b.len() {
            // Truncated: the final byte may still arrive.
            return (0, None);
        }
        // Special case for URxvt keys: CSI <number> $ is an invalid
        // sequence, but URxvt uses it for shift modified keys.
        if intermed == b'$' && i > 0 && b[i - 1] == b'$' {
            let mut buf = b[..i - 1].to_vec();
            buf.push(b'~');
            // The reconstructed buffer is complete by construction.
            let (n, ev) = parse_csi(&buf, flags, false);
            if let Some(Event::Key(mut k)) = ev {
                k.meta |= Meta::Shift;
                return (n, Some(Event::Key(k)));
            }
        }
        return (i, unknown(&b[..i]));
    }

    let final_byte = b[i];
    i += 1;

    let parameters = Params::new(&params);

    // (prefix, intermediate, final). Arms yield `None` to fall through to
    // an unknown sequence (the reference decoder's `break`).
    let event: Option<Event> = match (prefix, intermed, final_byte) {
        // Report Mode (DECRPM) — DEC mode.
        // @RESTORE(Event::ModeReport):
        #[cfg(any())]
        (b'?', b'$', b'y') => 'arm: {
            let Some(mode) = parameters.get_value(0) else {
                break 'arm None;
            };
            let value = parameters.get_or(1, 0) as u16;
            Some(Event::ModeReport {
                mode: Mode::Dec(mode),
                value,
            })
        }
        // Primary Device Attributes.
        // @RESTORE(Event::PrimaryDeviceAttributes):
        #[cfg(any())]
        (b'?', 0, b'c') => Some(parse_primary_dev_attrs(parameters)),
        // Secondary Device Attributes.
        // @RESTORE(Event::SecondaryDeviceAttributes):
        #[cfg(any())]
        (b'>', 0, b'c') => Some(parse_secondary_dev_attrs(parameters)),
        // Kitty keyboard enhancement flags query reply.
        // @RESTORE(Event::KeyEnhancements):
        #[cfg(any())]
        (b'?', 0, b'u') => {
            let flags = parameters.get_value(0).map_or(-1, i32::from);
            Some(Event::KeyEnhancements(flags))
        }
        // DECXCPR cursor position report. This report may include a
        // third parameter for the page number, which we don't need.
        // @RESTORE(Event::CursorPosition):
        #[cfg(any())]
        (b'?', 0, b'R') => 'arm: {
            let row = parameters.get_or(0, 1);
            let Some(col) = parameters.get(1).map(|p| p.get_or(1)) else {
                break 'arm None;
            };
            Some(Event::CursorPosition(Point::new(col - 1, row - 1)))
        }
        (b'<', 0, b'm' | b'M') => {
            // SGR mouse
            if parameters.len() == 3 {
                Some(parse_sgr_mouse(final_byte, parameters))
            } else {
                None
            }
        }
        // XTerm modifyOtherKeys mode report.
        // @RESTORE(Event::ModifyOtherKeys):
        #[cfg(any())]
        (b'>', 0, b'm') => 'arm: {
            if parameters.get(0).map(|p| p.get_or(0)) != Some(4) {
                break 'arm None;
            }
            let Some(val) = parameters.get_value(1) else {
                break 'arm None;
            };
            Some(Event::ModifyOtherKeys(val as u8))
        }
        (b'?', 0, b'n') => {
            // Light/dark color scheme report (CSI ? 997 ; 1/2 n)
            match (parameters.get_or_int(0, -1), parameters.get_or_int(1, -1)) {
                (997, 1) => Some(Event::ColorScheme(ColorScheme::Dark)),
                (997, 2) => Some(Event::ColorScheme(ColorScheme::Light)),
                _ => None,
            }
        }
        (0, 0, b'I') => Some(Event::Focus),
        (0, 0, b'O') => Some(Event::Blur),
        (0, 0, b'R') => 'arm: {
            // Cursor position report OR modified F3.
            if parameters.len() == 2 {
                let row = parameters.get_or(0, 1);
                let col = parameters.get_or(1, 1);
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
                        KeyEvent::Down(Key::F(3)).and(Meta::from_xterm(col - 1)),
                    ));
                }
                break 'arm None;
            }

            if !parameters.is_empty() {
                break 'arm None;
            }

            // Unmodified F3 key (CSI R)
            parse_legacy_key(final_byte, parameters)
        }
        (0, 0, b'a'..=b'd' | b'A'..=b'F' | b'H' | b'P'..=b'S' | b'Z') => {
            parse_legacy_key(final_byte, parameters)
        }
        (0, 0, b'M') => {
            // X10 mouse encoding: CSI M followed by three raw payload
            // bytes (Cb Cx Cy).
            if i + 3 > b.len() {
                if more {
                    // Truncated: the payload may still arrive.
                    return (0, None);
                }
                return (i, unknown_csi(&b[..i]));
            }
            return (i + 3, Some(parse_x10_mouse(&b[i..i + 3])));
        }
        // Report Mode (DECRPM) — ANSI mode.
        // @RESTORE(Event::ModeReport):
        #[cfg(any())]
        (0, b'$', b'y') => 'arm: {
            let Some(mode) = parameters.param(0, -1) else {
                break 'arm None;
            };
            if mode == -1 {
                break 'arm None;
            }
            let Some(value) = parameters.param(1, 0) else {
                break 'arm None;
            };
            Some(Event::ModeReport {
                mode: Mode::Ansi(mode as u16),
                value: value as u16,
            })
        }
        (0, 0, b'u') => {
            // Kitty keyboard protocol & CSI u (fixterms)
            if parameters.is_empty() {
                return (i, unknown_csi(&b[..i]));
            }
            Some(parse_kitty_key(parameters))
        }
        // NOTE: CSI _ (Win32 Input Mode) intentionally not supported.
        (0, 0, b'@' | b'^' | b'~') => 'arm: {
            if parameters.is_empty() {
                break 'arm unknown_csi(&b[..i]);
            }

            let param = parameters.get_or(0, 0);
            if final_byte == b'~' {
                match param {
                    27 => {
                        // XTerm modifyOtherKeys 2
                        if parameters.len() != 3 {
                            break 'arm unknown_csi(&b[..i]);
                        }
                        break 'arm Some(parse_xterm_modify_other_keys(parameters));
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
                1 if flags.contains(DecoderFlags::Find) => Key::Find,
                1 => Key::Home,
                2 => Key::Insert,
                3 => Key::Delete,
                4 if flags.contains(DecoderFlags::Select) => Key::Select,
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
            if let Some(m ) = parameters.get_value(1) {
                k.meta |= Meta::from_xterm(m - 1);
            }

            // Handle URxvt weird keys.
            match final_byte {
                // Don't forget to handle Kitty keyboard protocol.
                b'~' => break 'arm Some(parse_kitty_key_ext(parameters, k)),
                b'^' => k.meta |= Meta::Ctrl,
                b'@' => k.meta |= Meta::Ctrl | Meta::Shift,
                _ => {}
            }

            Some(Event::Key(k))
        }
        (0, 0, b't') => 'arm: {
            let Some(param) = parameters.get(0).map(|p| p.get_or(0)) else {
                break 'arm None;
            };

            match (param, parameters.len()) {
                // Report terminal window size in pixels.
                // @RESTORE(Event::PixelSize):
                #[cfg(any())]
                (4, 3) => {
                    let height = parameters.get_or(1, 0);
                    let width = parameters.get_or(2, 0);
                    break 'arm Some(Event::PixelSize(Size::new(width, height)));
                }
                // Report terminal character cell size.
                // @RESTORE(Event::CellSize):
                #[cfg(any())]
                (6, 3) => {
                    let height = parameters.get_or(1, 0);
                    let width = parameters.get_or(2, 0);
                    break 'arm Some(Event::CellSize(Size::new(width, height)));
                }
                (8, 3) => {
                    // Report terminal window size in cells.
                    let height = parameters.get_or(1, 0);
                    let width = parameters.get_or(2, 0);
                    break 'arm Some(Event::Resize(Size::new(width as u16, height as u16)));
                }
                (48, 5) => {
                    // In-band terminal size report: cells + pixels. The
                    // pixel part has no Event variant and is dropped.
                    // @RESTORE(Event::PixelSize): report both (Multi).
                    let cell_height = parameters.get_or(1, 0);
                    let cell_width = parameters.get_or(2, 0);
                    break 'arm Some(Event::Resize(Size::new(
                        cell_width as u16,
                        cell_height as u16,
                    )));
                }
                _ => {}
            }

            // Any other window operation.
            // @RESTORE(Event::WindowOp):
            // let args = pa.iter().skip(1).map(|p| p.get_or(0)).collect();
            // Some(Event::WindowOp { op: param, args })
            None
        }
        _ => None,
    };

    match event {
        Some(event) => (i, Some(event)),
        None => (i, unknown_csi(&b[..i])),
    }
}
