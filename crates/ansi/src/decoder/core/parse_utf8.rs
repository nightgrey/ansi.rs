use std::process::exit;
use std::str::Utf8Error;
use simdutf8::compat::from_utf8;
use crate::Control::{US, DEL};
use crate::decoder::{DecoderFlags, parse_control, unknown};
use crate::events::{Event, KeyEvent, Key, HasMeta, Meta};
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete, UnicodeSegmentation};
use utils::Incremental;

pub fn parse_utf8(b: &[u8], flags: DecoderFlags, more: bool) -> Incremental<Event> {
    if b.is_empty() {
        return Incremental::Advance(0);
    }

    let c = b[0];
    if c <= US || c == DEL {
        // Control codes get handled by parse_control.
        return Incremental::Ok(parse_control(c, flags), 1);
    } else if c < DEL {
        // ASCII printable characters
        let code = c as char;
        let mut k = KeyEvent::Down(Key::Char(code));
        if code.is_ascii_uppercase() {
            // Convert upper case letters to lower case + shift modifier.
            k.code = Key::Char(code.to_ascii_lowercase());
            k.meta |= Meta::Shift;
        }
        return Incremental::Ok(Event::Key(k), 1);
    }

    // // Multi-byte UTF-8: report the first grapheme cluster. Only the
    // // longest valid UTF-8 prefix (capped, so a pathological cluster
    // // doesn't make us re-validate an entire paste buffer) participates
    // // in segmentation; a cluster cut off by the cap or by invalid bytes
    // // is simply reported in pieces, the same as one split across reads.
    const MAX_CLUSTER: usize = 64;
    let str = match from_utf8(&b[..b.len().min(MAX_CLUSTER)]) {
        Ok(str) => str,
        Err(e) if e.valid_up_to() == 0 && e.error_len().is_none() && more => return Incremental::Advance(0),
        Err(e) if e.valid_up_to() == 0 => return Incremental::Ok(unknown(&b[..1]), 1),
        Err(e) => from_utf8(&b[..e.valid_up_to()]).unwrap(),
    };
    // let mut cursor = GraphemeCursor::new(0, str.len(), true);
    // match cursor.next_boundary(&str, 0) {
    //     Ok(Some(offset)) => {
    //         let cluster = &str[..offset];
    //         match offset {
    //             0 => (1, unknown(cluster.as_bytes())),
    //             _ => {
    //                 let next_char_boundary = cluster.ceil_char_boundary(1);
    //                 (cluster.len(), Some(Event::Keydown(if next_char_boundary == cluster.len() {
    //                     Key::Char(cluster.chars().next().unwrap())
    //                 } else {
    //                     Key::Extended(cluster.into())
    //                 })))
    //             }
    //         }
    //     },
    //     Ok(None) => {
    //         (1, unknown(&b[..1]))
    //     }
    //     Err(_) => (1, Some(Event::Keydown(Key::Char(char::REPLACEMENT_CHARACTER))))
    // }

    let cluster = str.graphemes(true).next().unwrap_or(str);
    let code = if cluster.ceil_char_boundary(1) == cluster.len() {
        Key::Char(cluster.chars().next().unwrap_or(char::REPLACEMENT_CHARACTER))
    } else {
        Key::Extended(cluster.into())
    };

    Incremental::Ok(Event::Key(KeyEvent::Down(code)), cluster.len())
}
