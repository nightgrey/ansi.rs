use crate::parser::{Action, State};
use maybe::Maybe;
use std::fmt::from_fn;


memspan::skip_class! {
    pub fn skip_ground(
        ranges = [0x21..=0xFF],
    );
}

memspan::skip_class! {
    pub fn skip_osc_data(
        ranges = [0x20..=0xFF],
    );
}

memspan::skip_class! {
    pub fn skip_dcs_data(
        ranges = [0x20..=0x7E, 0x80u8..=0xFFu8],
    );
}

pub type AccumulatingIntermediates = tinyvec::ArrayVec<[u8; 2]>;

#[derive(Debug)]
pub struct Utf8 {
    inner: [u8; char::MAX_LEN_UTF8],
    codepoint: u32,
    len: u8,
}

const impl Utf8 {
    const CONTINUATION_MASK: u8 = 0b0011_1111;

    pub const REPLACEMENT_CHARACTER: Self = Self {
        inner: [239, 191, 189, 0],
        codepoint: char::REPLACEMENT_CHARACTER as u32,
        len: 3,
    };
    pub const EMPTY: Self = Self {
        inner: [0; char::MAX_LEN_UTF8],
        codepoint: 0,
        len: 0,
    };

    pub fn new() -> Self {
        Self {
            inner: [0; char::MAX_LEN_UTF8],
            codepoint: 0,
            len: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_partial(&self) -> bool {
        // If the byte at [len - 1] is 0 for a multi-byte sequence (len >= 2), the last continuation byte hasn't been written yet.
        self.len >= 2 && self.inner[(self.len - 1) as usize] == 0
    }

    #[inline]
    pub fn set_byte_1(&mut self, byte: u8) {
        self.codepoint |= (byte & Utf8::CONTINUATION_MASK) as u32;
        self.set(byte, 1);
    }

    #[inline]
    pub fn set_byte_2_top(&mut self, byte: u8) {
        self.codepoint |= ((byte & 0b0001_1111) as u32) << 6;
        self.set_top(byte, 2);
    }

    #[inline]
    pub fn set_byte_2(&mut self, byte: u8) {
        self.codepoint |= ((byte & Utf8::CONTINUATION_MASK) as u32) << 6;
        self.set(byte, 2);
    }

    #[inline]
    pub fn set_byte_3_top(&mut self, byte: u8) {
        self.codepoint |= ((byte & 0b0000_1111) as u32) << 12;
        self.set_top(byte, 3);
    }

    #[inline]
    pub fn set_byte_3(&mut self, byte: u8) {
        self.codepoint |= ((byte & Utf8::CONTINUATION_MASK) as u32) << 12;
        self.set(byte, 3);
    }

    #[inline]
    pub fn set_byte_4_top(&mut self, byte: u8) {
        self.codepoint |= ((byte & 0b0000_0111) as u32) << 18;
        self.set_top(byte, 4);
    }

    #[inline]
    fn set(&mut self, byte: u8, from: usize) {
        debug_assert!(from <= self.len as usize);
        self.inner[self.len as usize - from] = byte;
    }

    #[inline]
    fn set_top(&mut self, byte: u8, len: usize) {
        debug_assert!(len <= char::MAX_LEN_UTF8);
        self.len = len as u8;
        self.inner[0] = byte;
    }

    #[inline]
    pub fn clear(&mut self) {
        *self = Self::EMPTY;
    }

    #[inline]
    pub fn as_char(&self) -> char {
        unsafe { char::from_u32_unchecked(self.codepoint) }
    }
}

const impl AsRef<[u8]> for Utf8 {
    fn as_ref(&self) -> &[u8] {
        &self.inner[..self.len as usize]
    }
}

const impl Default for Utf8 {
    fn default() -> Self {
        Self::EMPTY
    }
}

// ANSI color codes
const BOLD: &str = "\x1b[1m";

const FG_GREY: &str = "\x1b[38;2;150;150;150m";
const BLUE: &str = "\x1b[34m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const MAGENTA: &str = "\x1b[35m";
const RESET: &str = "\x1b[0m";

pub fn fmt_byte(byte: u8) -> String {
    format!("{YELLOW}[0x{byte:02X}]{RESET}")
}
pub fn debug_advance(bytes: &[u8]) {
    eprintln!("\n{GREEN}{s:?}{RESET} ", s = String::from_utf8_lossy(bytes));
}

pub fn debug_transition(
    byte: u8,
    from: State,
    to: State,
    action: Action,
    exit: Action,
    entry: Action,
) {
    eprintln!(
        "{}",
        from_fn(|f| {
            // Byte
            write!(f, "{}", fmt_byte(byte))?;

            if from == to {
                write!(f, " {BOLD}{BLUE}..{RESET}")?;

                if action.is_some() {
                    write!(f, " {MAGENTA}@ {action}{RESET}")?;
                }
            } else {
                // State
                write!(f, " {BOLD}{BLUE} {to}{RESET}")?;

                if action.is_some() {
                    write!(f, " {MAGENTA}@ {action}{RESET}")?;
                }

                if entry.is_some() || exit.is_some() {
                    write!(f, " {FG_GREY}+ ")?;

                    if entry.is_some() && exit.is_some() {
                        write!(f, "{entry}..{exit}")?;
                    } else if entry.is_some() {
                        write!(f, "{entry}..")?;
                    } else if exit.is_some() {
                        write!(f, "..{exit}")?;
                    } else {
                        write!(f, "..")?;
                    }

                    write!(f, "{RESET}")?;
                }
            }
            Ok(())
        })
    );
}

pub fn debug_print(bytes: &[u8], len: usize) {
    eprintln!(
        "{}",
        from_fn(|f| {
            let byte = bytes[0];
            write!(f, "{}", fmt_byte(byte))?;

            // Byte
            write!(
                f,
                " {BOLD}{BLUE}{RESET}{:?} ",
                String::from_utf8_lossy(&bytes[..len]),
            )?;

            write!(f, "{MAGENTA}@ [..{len}]{RESET}")
        })
    );
}
