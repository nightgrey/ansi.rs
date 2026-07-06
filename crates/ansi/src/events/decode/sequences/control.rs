use crate::Control::*;
use crate::events::Event;
use crate::events::KeyEvent;
use crate::events::*;

pub fn parse_control(b: u8, flags: DecoderFlags) -> Event {
    let k = match b {
        NUL => {
            if flags.contains(DecoderFlags::CtrlAt) {
                KeyEvent::Down(Code::Char('@')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Code::Space).and(Meta::Ctrl)
            }
        }
        BS => KeyEvent::Down(Code::Char('h')).and(Meta::Ctrl),
        TAB => {
            if flags.contains(DecoderFlags::CtrlI) {
                KeyEvent::Down(Code::Char('i')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Code::Tab)
            }
        }
        CR => {
            if flags.contains(DecoderFlags::CtrlM) {
                KeyEvent::Down(Code::Char('m')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Code::Enter)
            }
        }
        ESC => {
            if flags.contains(DecoderFlags::CtrlOpenBracket) {
                KeyEvent::Down(Code::Char('[')).and(Meta::Ctrl)
            } else {
                KeyEvent::Down(Code::Escape)
            }
        }
        DEL => {
            if flags.contains(DecoderFlags::Backspace) {
                KeyEvent::Down(Code::Delete)
            } else {
                KeyEvent::Down(Code::Backspace)
            }
        }
        SP => KeyEvent::Down(Code::Space),
        // Use lower case letters for control codes.
        SOH..=SUB => KeyEvent::Down(Code::Char((b + 0x60) as char)).and(Meta::Ctrl),
        FS..=US => KeyEvent::Down(Code::Char((b + 0x40) as char)).and(Meta::Ctrl),
        _ => return Event::Key(KeyEvent::Down(Code::Null)),
    };
    Event::Key(k)
}
