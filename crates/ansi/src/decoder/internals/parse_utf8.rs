use crate::Control::{US, DEL};
use crate::decoder::{DecoderFlags, parse_control, unknown};
use crate::events::{Event, KeyEvent, Key, MetaEvent, Meta};
use unicode_segmentation::UnicodeSegmentation;

pub fn parse_utf8(b: &[u8], flags: DecoderFlags, more: bool) -> (usize, Option<Event>) {
    if b.is_empty() {
        return (0, None);
    }

    let c = b[0];
    if c <= US || c == DEL {
        // Control codes get handled by parse_control.
        return (1, Some(parse_control(c, flags)));
    } else if c < DEL {
        // ASCII printable characters
        let code = c as char;
        let mut k = KeyEvent::Down(Key::Char(code));
        if code.is_ascii_uppercase() {
            // Convert upper case letters to lower case + shift modifier.
            k.code = Key::Char(code.to_ascii_lowercase());
            k.meta |= Meta::Shift;
        }
        return (1, Some(Event::Key(k)));
    }

    // Multi-byte UTF-8: report the first grapheme cluster. Only the
    // longest valid UTF-8 prefix (capped, so a pathological cluster
    // doesn't make us re-validate an entire paste buffer) participates
    // in segmentation; a cluster cut off by the cap or by invalid bytes
    // is simply reported in pieces, the same as one split across reads.
    const MAX_CLUSTER: usize = 64;
    let prefix = &b[..b.len().min(MAX_CLUSTER)];
    let valid = match str::from_utf8(prefix) {
        Ok(s) => s,
        // `error_len() == None` means the buffer ends inside a code
        // point — with more input coming, hold it back instead of
        // mangling the split character into a dropped byte.
        Err(e) if e.valid_up_to() == 0 && e.error_len().is_none() && more => return (0, None),
        Err(e) if e.valid_up_to() == 0 => return (1, unknown(&b[..1])),
        Err(e) => str::from_utf8(&prefix[..e.valid_up_to()]).unwrap(),
    };

    let cluster = valid.graphemes(true).next().unwrap_or(valid);
    let mut chars = cluster.chars();
    let first = chars.next().unwrap_or(char::REPLACEMENT_CHARACTER);
    let code = if chars.next().is_some() {
        // Use `Code::Extended` for multi-codepoint graphemes.
        Key::Extended(cluster.into())
    } else {
        Key::Char(first)
    };

    (cluster.len(), Some(Event::Key(KeyEvent::Down(code))))
}
