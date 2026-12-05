use crate::control::*;
use crate::decoder::{DecoderEncoding, parse_alt, parse_st_terminated};
use crate::event::{Event, Key, KeyEvent, WithMeta};
use utils::Incremental;

pub fn parse_apc(b: &[u8], _flags: DecoderEncoding, more: bool) -> Incremental<Event> {
    if let Some(is_alt) = parse_alt(b, more) {
        return if is_alt {
            Incremental::Some(KeyEvent::Down(Key::Char(b[1] as char)).and_alt().into(), 2)
        } else {
            Incremental::None(0)
        };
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
    parse_st_terminated(b, APC, b'_', None, more)
}
