use core::{fmt};
use std::borrow::Borrow;
use std::intrinsics::transmute;
use std::slice;
use derive_more::{Display, FromStrError};
use rustix::path::Arg;
use thiserror::Error;

#[derive(Copy,Hash)]
#[derive_const(Eq, Clone, PartialEq)]
#[repr(u8)]
pub enum Control {
    /// **Null** (U+0000)
    NUL = 0,
    /// **Start of Heading** (U+0001)
    SOH = 1,
    /// **Start of Text** (U+0002)
    STX = 2,
    /// **End of Text** (U+0003)
    ETX = 3,
    /// **End of Transmission** (U+0004)
    EOT = 4,
    /// **Enquiry** (U+0005)
    ENQ = 5,
    /// **Acknowledgment** (U+0006)
    ACK = 6,
    /// **Bell** (U+0007)
    BEL = 7,
    /// **Backspace** (U+0008)
    BS = 8,
    /// **Horizontal Tabulation** (U+0009)
    TAB = 9,
    /// **Line Feed** (U+000A)
    LF = 10,
    /// **Vertical Tabulation** (U+000B)
    VT = 11,
    /// **Form Feed** (U+000C)
    FF = 12,
    /// **Carriage Return** (U+000D)
    CR = 13,
    /// **Shift Out** (U+000E)
    SO = 14,
    /// **Shift In** (U+000F)
    SI = 15,
    /// **Data Link Escape** (U+0010)
    DLE = 16,
    /// **Device Control One** (U+0011)
    DC1 = 17,
    /// **Device Control Two** (U+0012)
    DC2 = 18,
    /// **Device Control Three** (U+0013)
    DC3 = 19,
    /// **Device Control Four** (U+0014)
    DC4 = 20,
    /// **Negative Acknowledge** (U+0015)
    NAK = 21,
    /// **Synchronous Idle** (U+0016)
    SYN = 22,
    /// **End of Transmission Block** (U+0017)
    ETB = 23,
    /// **Cancel** (U+0018)
    CAN = 24,
    /// **End of Medium** (U+0019)
    EM = 25,
    /// **Substitute** (U+001A)
    SUB = 26,
    /// **Escape** (U+001B)
    ESC = 27,
    /// **File Separator** (U+001C)
    FS = 28,
    /// **Group Separator** (U+001D)
    GS = 29,
    /// **Record Separator** (U+001E)
    RS = 30,
    /// **Unit Separator** (U+001F)
    US = 31,
    /// **Delete** (U+007F)
    DEL = 127,
}

impl Control {
    /// The character with the lowest ASCII code.
    pub const MIN: Self = Self::NUL;

    /// The character with the highest ASCII code.
    pub const MAX: Self = Self::DEL;

    /// Creates an ASCII character from the byte `b`,
    /// or returns `None` if it's too large.
    #[inline]
    pub const fn from_u8(b: u8) -> Option<Self> {
        if b <= 31 || b == 127 {
            // SAFETY: Just checked that `b` is in-range
            Some(unsafe { Self::from_u8_unchecked(b) })
        } else {
            None
        }
    }

    /// Creates an ASCII character from the byte `b`,
    /// without checking whether it's valid.
    ///
    /// # Safety
    ///
    /// `b` must be in `0..=31` or `127`, or else this is UB.
    #[inline]
    pub const unsafe fn from_u8_unchecked(b: u8) -> Self {
        // SAFETY: Our safety precondition is that `b` is in-range.
        unsafe { transmute(b) }
    }

    /// Gets this ASCII character as a byte.
    #[inline]
    pub const fn to_u8(self) -> u8 {
        self as u8
    }

    /// Gets this ASCII character as a `char` Unicode Scalar Value.
    #[inline]
    pub const fn to_char(self) -> char {
        self as u8 as char
    }

    /// Views this ASCII character as a one-code-unit UTF-8 `str`.
    #[inline]
    pub const fn as_str(&self) -> &str {
        slice::from_ref(self).as_str()
    }

    /// Returns an iterator that produces an escaped version of a
    /// character.
    #[inline]
    pub fn escape_ascii(self) -> std::ascii::EscapeDefault {
        std::ascii::escape_default(self.to_u8())
    }
}

impl fmt::Debug for Control {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(str::from_utf8(&[self.escape_ascii().next().unwrap()]).unwrap())
    }
}

impl fmt::Display for Control {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        <str as fmt::Display>::fmt(self.as_str(), f)
    }
}

#[derive(Debug, Error)]
#[error("invalid control character: {0}")]
pub struct ParseControlError(u8);

const impl TryFrom<u8> for Control {
    type Error = ParseControlError;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if matches!(value, b'\0'..=b'\x1F' | b'\x7F') {
            Ok(unsafe { std::mem::transmute(value) } )
        } else {
            Err(ParseControlError(value))
        }
    }
}

const impl TryFrom<char> for Control {
    type Error = ParseControlError;
    fn try_from(value: char) -> Result<Self, Self::Error> {
        Control::try_from(value as u8)
    }
}

impl std::str::FromStr for Control {
    type Err = FromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Match against uppercase names only (the canonical form)
        match s.to_ascii_uppercase().as_str() {
            "NUL" => Ok(Control::NUL),
            "SOH" => Ok(Control::SOH),
            "STX" => Ok(Control::STX),
            "ETX" => Ok(Control::ETX),
            "EOT" => Ok(Control::EOT),
            "ENQ" => Ok(Control::ENQ),
            "ACK" => Ok(Control::ACK),
            "BEL" => Ok(Control::BEL),
            "BS" => Ok(Control::BS),
            "TAB" => Ok(Control::TAB),
            "LF" => Ok(Control::LF),
            "VT" => Ok(Control::VT),
            "FF" => Ok(Control::FF),
            "CR" => Ok(Control::CR),
            "SO" => Ok(Control::SO),
            "SI" => Ok(Control::SI),
            "DLE" => Ok(Control::DLE),
            "DC1" => Ok(Control::DC1),
            "DC2" => Ok(Control::DC2),
            "DC3" => Ok(Control::DC3),
            "DC4" => Ok(Control::DC4),
            "NAK" => Ok(Control::NAK),
            "SYN" => Ok(Control::SYN),
            "ETB" => Ok(Control::ETB),
            "CAN" => Ok(Control::CAN),
            "EM" => Ok(Control::EM),
            "SUB" => Ok(Control::SUB),
            "ESC" => Ok(Control::ESC),
            "FS" => Ok(Control::FS),
            "GS" => Ok(Control::GS),
            "RS" => Ok(Control::RS),
            "US" => Ok(Control::US),
            "DEL" => Ok(Control::DEL),
            _ => Err(FromStrError::new("Control")),
        }
    }
}

const impl PartialEq<u8> for Control {
    fn eq(&self, other: &u8) -> bool {
        *self as u8 == *other
    }
}

const impl PartialEq<Control> for u8 {
    fn eq(&self, other: &Control) -> bool {
        PartialEq::eq(other, self)
    }
}

const impl PartialEq<char> for Control {
    fn eq(&self, other: &char) -> bool {
        PartialEq::eq(self, &(*other as u8))
    }
}

const impl PartialEq<Control> for char {
    fn eq(&self, other: &Control) -> bool {
        PartialEq::eq(other, &(*self as u8))
    }
}

macro_rules! into_int_impl {
    ($($ty:ty)*) => {
        $(
            const impl From<Control> for $ty {
                #[inline]
                fn from(chr: Control) -> $ty {
                    chr as u8 as $ty
                }
            }
        )*
    }
}

into_int_impl!(u8 u16 u32 u64 u128 char);

const trait ControlExt {
    fn as_str(&self) -> &str;
    fn as_bytes(&self) -> &[u8];
}

const impl ControlExt for [Control] {
    #[inline]
    fn as_str(&self) -> &str {
        let ascii_ptr: *const Self = self;
        let str_ptr = ascii_ptr as *const str;
        // SAFETY: Each ASCII codepoint in UTF-8 is encoded as one single-byte
        // code unit having the same value as the ASCII byte.
        unsafe { &*str_ptr }
    }

    /// Views this slice of ASCII characters as a slice of `u8` bytes.
    #[inline]
    fn as_bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}
