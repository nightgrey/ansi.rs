// ---- Mouse -----------------------------------------------------------------

use crate::events::{
    Meta, Params,
};
use geometry::Point;
use crate::events::Event;
use crate::events::{PointerButton, PointerEvent, PointerKind};
use crate::events::{ScrollButton, ScrollEvent, ScrollKind};

/// Decodes the button bitfield shared by the X10 and SGR encodings.
/// `sgr_release` is the SGR `m` (as opposed to `M`) final byte; X10 encodes
/// releases in the button bits instead.
///
/// See <https://invisible-island.net/xterm/ctlseqs/ctlseqs.html#h3-Extended-coordinates>
pub fn parse_x10_sgr_mouse_event(param: i32, x: i32, y: i32, sgr_release: bool) -> Event {
    let position = Point::new(x.max(0) as u16, y.max(0) as u16);

    // Mouse bit shifts.
    const BIT_SHIFT: i32 = 0b0000_0100;
    const BIT_ALT: i32 = 0b0000_1000;
    const BIT_CTRL: i32 = 0b0001_0000;
    const BIT_MOTION: i32 = 0b0010_0000;
    const BIT_WHEEL: i32 = 0b0100_0000;
    const BIT_ADD: i32 = 0b1000_0000; // additional buttons 8-11
    const BITS_MASK: i32 = 0b0000_0011;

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
            kind: ScrollKind::Move,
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
            PointerKind::Move
        } else if is_release {
            PointerKind::Up
        } else {
            PointerKind::Down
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
    let x = pa.param(1, 1).unwrap_or(1);
    let y = pa.param(2, 1).unwrap_or(1);
    let release = final_byte == b'm';
    // (1,1) is the upper left; normalize to (0,0).
    parse_x10_sgr_mouse_event(pa.param(0, 0).unwrap_or(0), x - 1, y - 1, release)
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
    const X10_MOUSE_BYTE_OFFSET: i32 = 32;

    let mut b = v[0] as i32;
    if b >= X10_MOUSE_BYTE_OFFSET {
        // b < 32 should be impossible, but be defensive.
        b -= X10_MOUSE_BYTE_OFFSET;
    }
    // (1,1) is the upper left; normalize to (0,0).
    let x = v[1] as i32 - X10_MOUSE_BYTE_OFFSET - 1;
    let y = v[2] as i32 - X10_MOUSE_BYTE_OFFSET - 1;

    parse_x10_sgr_mouse_event(b, x, y, false)
}
