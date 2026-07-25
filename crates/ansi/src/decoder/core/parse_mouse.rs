// ---- Mouse -----------------------------------------------------------------

use crate::Params;
use crate::core::Parameterized;
use crate::events::{
    Event, Meta, PointerEventKind, PointerButton, PointerEvent, ScrollButton, ScrollEvent,
    ScrollEventKind,
};
use geometry::Point;
use utils::Incremental;

/// Fast path for SGR (1006) mouse reports: `CSI < Cb ; Cx ; Cy (M|m)`.
///
/// Mouse motion is the highest-frequency terminal input, so this parses the
/// three decimal fields straight from the bytes, skipping the general
/// parameter accumulator (a nested values+starts structure the mouse case
/// never needs). `start` is the index of the `<` private marker.
///
/// Returns `Some(result)` when the bytes are a clean 3-field SGR mouse
/// sequence (or, under `more`, a truncated prefix of one). Returns `None` for
/// anything else — omitted fields, sub-parameters, a wrong field count,
/// absurd values, malformed input — so the caller falls back to the full CSI
/// parser, which handles those exactly as before.
#[inline]
pub fn parse_sgr_mouse_fast(b: &[u8], start: usize, more: bool) -> Option<Incremental<Event>> {
    let mut i = start + 1; // skip `<`
    let mut nums = [0u16; 3];
    for (idx, slot) in nums.iter_mut().enumerate() {
        let mut v: u32 = 0;
        let field_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            v = v * 10 + u32::from(b[i] - b'0');
            if v > u32::from(u16::MAX) {
                return None; // absurd value: let the general path saturate it
            }
            i += 1;
        }
        if i == field_start {
            // No digit: ran off the end, or hit an omitted field / sub-param.
            return (i >= b.len() && more).then_some(Incremental::Advance(0));
        }
        *slot = v as u16;
        if idx < 2 {
            // Fields are `;`-separated.
            match b.get(i) {
                Some(b';') => i += 1,
                Some(_) => return None,
                None => return more.then_some(Incremental::Advance(0)),
            }
        }
    }
    // Final byte: `M` press/motion, `m` release.
    let release = match b.get(i) {
        Some(b'M') => false,
        Some(b'm') => true,
        Some(_) => return None,
        None => return more.then_some(Incremental::Advance(0)),
    };
    i += 1;
    // (1,1) is the upper left; normalize to (0,0) — matching `parse_sgr_mouse`.
    let event = parse_x10_sgr_mouse_event(
        nums[0],
        nums[1].wrapping_sub(1),
        nums[2].wrapping_sub(1),
        release,
    );
    Some(Incremental::Ok(event, i))
}

/// Decodes the button bitfield shared by the X10 and SGR encodings.
/// `sgr_release` is the SGR `m` (as opposed to `M`) final byte; X10 encodes
/// releases in the button bits instead.
///
/// See <https://invisible-island.net/xterm/ctlseqs/ctlseqs.html#h3-Extended-coordinates>
pub fn parse_x10_sgr_mouse_event(param: u16, x: u16, y: u16, sgr_release: bool) -> Event {
    let position = Point::new(x, y);

    // Mouse bit shifts.
    const BIT_SHIFT: u16 = 0b0000_0100;
    const BIT_ALT: u16 = 0b0000_1000;
    const BIT_CTRL: u16 = 0b0001_0000;
    const BIT_MOTION: u16 = 0b0010_0000;
    const BIT_WHEEL: u16 = 0b0100_0000;
    const BIT_ADD: u16 = 0b1000_0000; // additional buttons 8-11
    const BITS_MASK: u16 = 0b0000_0011;

    // Modifiers
    let mut meta = Meta::empty();
    if param & BIT_ALT != 0 {
        meta |= Meta::Alt;
    }
    if param & BIT_CTRL != 0 {
        meta |= Meta::Ctrl;
    }
    if param & BIT_SHIFT != 0 {
        meta |= Meta::Shift;
    }

    let mut is_release = sgr_release;

    // The additional-buttons bit takes precedence over the wheel bit.
    let button = if param & BIT_ADD != 0 {
        match param & BITS_MASK {
            0 => PointerButton::Backward,
            1 => PointerButton::Forward,
            2 => PointerButton::Button10,
            _ => PointerButton::Button11,
        }
    } else if param & BIT_WHEEL != 0 {
        // Wheel buttons don't have release events.
        return Event::Scroll(ScrollEvent {
            button: match param & BITS_MASK {
                0 => ScrollButton::Up,
                1 => ScrollButton::Down,
                2 => ScrollButton::Left,
                _ => ScrollButton::Right,
            },
            kind: ScrollEventKind::Move,
            meta,
            position,
        });
    } else {
        match param & BITS_MASK {
            0 => PointerButton::Left,
            1 => PointerButton::Middle,
            2 => PointerButton::Right,
            // X10 reports a button release as 0b0000_0011.
            _ => {
                is_release = true;
                PointerButton::None
            }
        }
    };

    // The motion bit doesn't get reported for wheel events.
    let is_motion = param & BIT_MOTION != 0;

    Event::Pointer(PointerEvent {
        button,
        // Motion can be reported as a release event in some terminals
        // (Windows Terminal), so motion takes precedence.
        kind: if is_motion {
            PointerEventKind::Move
        } else if is_release {
            PointerEventKind::Up
        } else {
            PointerEventKind::Down
        },
        meta,
        position,
    })
}

/// Parses SGR extended mouse events:
///
/// ```text
/// ESC [ < Cb ; Cx ; Cy (M or m)
/// ```
///
/// where `Cb` is the encoded button, `Cx`/`Cy` the coordinates, and `M`/`m`
/// press/release.
///
/// See <https://invisible-island.net/xterm/ctlseqs/ctlseqs.html#h3-Extended-coordinates>
pub fn parse_sgr_mouse(final_byte: u8, pa: Params) -> Event {
    let x = pa.main_or(1, 1);
    let y = pa.main_or(2, 1);
    let release = final_byte == b'm';
    // (1,1) is the upper left; normalize to (0,0).
    parse_x10_sgr_mouse_event(pa.main_or(0, 0), x - 1, y - 1, release)
}

/// Parses X10-encoded mouse events, the simplest kind. (The last release of
/// X10 was December 1986, by the way.) The original protocol limits the
/// coordinates to 223 (= 255 - 32).
///
/// ```text
/// ESC [M Cb Cx Cy
/// ```
///
/// `v` holds the three raw payload bytes (Cb Cx Cy).
///
/// See <http://www.xfree86.org/current/ctlseqs.html#Mouse%20Tracking>
pub fn parse_x10_mouse(v: &[u8]) -> Event {
    const X10_MOUSE_BYTE_OFFSET: u16 = 32;

    let mut b = u16::from(v[0]);
    if b >= X10_MOUSE_BYTE_OFFSET {
        // b < 32 should be impossible, but be defensive.
        b -= X10_MOUSE_BYTE_OFFSET;
    }
    // (1,1) is the upper left; normalize to (0,0).
    let x = u16::from(v[1]) - X10_MOUSE_BYTE_OFFSET - 1;
    let y = u16::from(v[2]) - X10_MOUSE_BYTE_OFFSET - 1;

    parse_x10_sgr_mouse_event(b, x, y, false)
}
