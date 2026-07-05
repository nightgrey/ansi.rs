use crate::Control::*;
use crate::events::Event;
use crate::events::KeyEvent;
use crate::events::*;

pub fn parse_apc(b: &[u8], flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if b.len() == 2 && b[0] == ESC {
        if more {
            // More input may turn this into a full APC sequence.
            return (0, None);
        }
        // Shortcut if this is an alt+_ key.
        return (
            2,
            Some(Event::Key(
                KeyEvent::Down(Code::Char(b[1] as char)).with_meta(Meta::Alt),
            )),
        );
    }

    // APC sequences are introduced by APC (0x9F) or ESC _. The only
    // recognized payload is the Kitty Graphics Protocol, which has no
    // Event variant.
    // @RESTORE(Event::KittyGraphics): pass the data callback again:
    // self.parse_st_terminated(APC, b'_', Some(&|data: &[u8]| {
    //     match data.first() {
    //         // Kitty Graphics Protocol
    //         Some(b'G') => {
    //             let mut parts = data[1..].splitn(2, |&c| c == b';');
    //             let options = parts.next().unwrap_or_default().to_vec();
    //             let payload = parts.next().unwrap_or_default().to_vec();
    //             Some(Event::KittyGraphics { options, payload })
    //         }
    //         _ => None,
    //     }
    // }), b)
    parse_st_terminated(APC, b'_', None, b, flags, more)
}
