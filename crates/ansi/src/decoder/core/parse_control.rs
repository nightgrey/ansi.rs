use crate::Control::{BS, CR, DEL, ESC, FS, NUL, SOH, SP, SUB, TAB, US};
use crate::decoder::decode::DecoderOptions;
use crate::events::{Event, WithMeta, Key, KeyEvent, Meta};

pub fn parse_control(b: u8, flags: DecoderOptions) -> Event {
    let k = match b {
        NUL => {
            if flags.contains(DecoderOptions::CtrlAt) {
                KeyEvent::Down(Key::Char('@')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Key::Space).and(Meta::Ctrl)
            }
        }
        BS => KeyEvent::Down(Key::Char('h')).and(Meta::Ctrl),
        TAB => {
            if flags.contains(DecoderOptions::CtrlI) {
                KeyEvent::Down(Key::Char('i')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Key::Tab)
            }
        }
        CR => {
            if flags.contains(DecoderOptions::CtrlM) {
                KeyEvent::Down(Key::Char('m')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Key::Enter)
            }
        }
        ESC => {
            if flags.contains(DecoderOptions::CtrlOpenBracket) {
                KeyEvent::Down(Key::Char('[')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Key::Escape)
            }
        }
        DEL => {
            if flags.contains(DecoderOptions::Backspace) {
                KeyEvent::Down(Key::Delete)
            } else {
                KeyEvent::Down(Key::Backspace)
            }
        }
        SP => KeyEvent::Down(Key::Space),
        // Use lower case letters for control codes.
        SOH..=SUB => KeyEvent::Down(Key::Char((b + 0x60) as char)).and(Meta::Ctrl),
        FS..=US => KeyEvent::Down(Key::Char((b + 0x40) as char)).and(Meta::Ctrl),
        _ => return Event::Key(KeyEvent::Down(Key::None)),
    };
    Event::Key(k)
}
