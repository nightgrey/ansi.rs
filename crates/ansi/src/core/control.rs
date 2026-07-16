#[allow(non_camel_case_types)]
pub mod Control {
    /// **Null** (U+0000)
    pub const NUL: u8 = 0x00;
    /// **Start of Heading** (U+0001)
    pub const SOH: u8 = 0x01;
    /// **Start of Text** (U+0002)
    pub const STX: u8 = 0x02;
    /// **End of Text** (U+0003)
    pub const ETX: u8 = 0x03;
    /// **End of Transmission** (U+0004)
    pub const EOT: u8 = 0x04;
    /// **Enquiry** (U+0005)
    pub const ENQ: u8 = 0x05;
    /// **Acknowledgment** (U+0006)
    pub const ACK: u8 = 0x06;
    /// **Bell** (U+0007)
    pub const BEL: u8 = 0x07;
    /// **Backspace** (U+0008)
    pub const BS: u8 = 0x08;
    /// **Horizontal Tabulation** (U+0009)
    pub const TAB: u8 = 0x09;
    /// **Line Feed** (U+000A)
    pub const LF: u8 = 0x0A;
    /// **Vertical Tabulation** (U+000B)
    pub const VT: u8 = 0x0B;
    /// **Form Feed** (U+000C)
    pub const FF: u8 = 0x0C;
    /// **Carriage Return** (U+000D)
    pub const CR: u8 = 0x0D;
    /// **Shift Out** (U+000E)
    pub const SO: u8 = 0x0E;
    /// **Shift In** (U+000F)
    pub const SI: u8 = 0x0F;
    /// **Data Link Escape** (U+0010)
    pub const DLE: u8 = 0x10;
    /// **Device Control One** (U+0011)
    pub const DC1: u8 = 0x11;
    /// **Device Control Two** (U+0012)
    pub const DC2: u8 = 0x12;
    /// **Device Control Three** (U+0013)
    pub const DC3: u8 = 0x13;
    /// **Device Control Four** (U+0014)
    pub const DC4: u8 = 0x14;
    /// **Negative Acknowledge** (U+0015)
    pub const NAK: u8 = 0x15;
    /// **Synchronous Idle** (U+0016)
    pub const SYN: u8 = 0x16;
    /// **End of Transmission Block** (U+0017)
    pub const ETB: u8 = 0x17;
    /// **Cancel** (U+0018)
    pub const CAN: u8 = 0x18;
    /// **End of Medium** (U+0019)
    pub const EM: u8 = 0x19;
    /// **Space** (U+0020)
    pub const SP: u8 = 0x20;
    /// **Substitute** (U+001A)
    pub const SUB: u8 = 0x1A;
    /// **Escape** (U+001B)
    pub const ESC: u8 = 0x1B;
    /// **File Separator** (U+001C)
    pub const FS: u8 = 0x1C;
    /// **Group Separator** (U+001D)
    pub const GS: u8 = 0x1D;
    /// **Record Separator** (U+001E)
    pub const RS: u8 = 0x1E;
    /// **Unit Separator** (U+001F)
    pub const US: u8 = 0x1F;
    /// **Delete** (U+007F)
    pub const DEL: u8 = 0x7F;
    /// **Padding Character** (U+0080)
    pub const PAD: u8 = 0x80;
    /// **High Octet Pre-set** (U+0081)
    pub const HOP: u8 = 0x81;
    /// **Break Permitted Here** (U+0082)
    pub const BPH: u8 = 0x82;
    /// **No Break Here** (U+0083)
    pub const NBH: u8 = 0x83;
    /// **Index** (U+0084)
    pub const IND: u8 = 0x84;
    /// **Next Line** (U+0085)
    pub const NEL: u8 = 0x85;
    /// **Start of Selected Area** (U+0086)
    pub const SSA: u8 = 0x86;
    /// **End of Selected Area** (U+0087)
    pub const ESA: u8 = 0x87;
    /// **Character Tabulation Set** (U+0088)
    pub const HTS: u8 = 0x88;
    /// **Character Tabulation With Justification** (U+0089)
    pub const HTJ: u8 = 0x89;
    /// **Line Tabulation Set** (U+008A)
    pub const VTS: u8 = 0x8A;
    /// **Partial Line Forward** (U+008B)
    pub const PLD: u8 = 0x8B;
    /// **Partial Line Backward** (U+008C)
    pub const PLU: u8 = 0x8C;
    /// **Reverse Line Feed** (U+008D)
    pub const RI: u8 = 0x8D;
    /// **Single Shift Two** (U+008E)
    pub const SS2: u8 = 0x8E;
    /// **Single Shift Three** (U+008F)
    pub const SS3: u8 = 0x8F;
    /// **Device Control String** (U+0090)
    pub const DCS: u8 = 0x90;
    /// **Private Use One** (U+0091)
    pub const PU1: u8 = 0x91;
    /// **Private Use Two** (U+0092)
    pub const PU2: u8 = 0x92;
    /// **Set Transmit State** (U+0093)
    pub const STS: u8 = 0x93;
    /// **Cancel Character** (U+0094)
    pub const CCH: u8 = 0x94;
    /// **Message Waiting** (U+0095)
    pub const MW: u8 = 0x95;
    /// **Start of Guarded Area** (U+0096)
    pub const SPA: u8 = 0x96;
    /// **End of Guarded Area** (U+0097)
    pub const EPA: u8 = 0x97;
    /// **Start of String** (U+0098)
    pub const SOS: u8 = 0x98;
    /// **Single Character Introducer** (U+0099)
    pub const SCI: u8 = 0x99;
    /// **Control Sequence Introducer** (U+009A)
    pub const CSI: u8 = 0x9A;
    /// **String Terminator** (U+009B)
    pub const ST: u8 = 0x9B;
    /// **Operating System Command** (U+009C)
    pub const OSC: u8 = 0x9C;
    /// **Privacy Message** (U+009D)
    pub const PM: u8 = 0x9D;
    /// **Application Program Command** (U+009E)
    pub const APC: u8 = 0x9E;
}



/*
use core::{fmt};
use std::intrinsics::transmute;
use std::slice;
use derive_more::{FromStrError};
use thiserror::Error;
use geometry::Contains;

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
    /// **Padding Character** (U+0080)
    PAD = 128,
    /// **High Octet Pre-set** (U+0081)
    HOP = 129,
    /// **Break Permitted Here** (U+0082)
    BPH = 130,
    /// **No Break Here** (U+0083)
    NBH = 131,
    /// **Index** (U+0084)
    IND = 132,
    /// **Next Line** (U+0085)
    NEL = 133,
    /// **Start of Selected Area** (U+0086)
    SSA = 134,
    /// **End of Selected Area** (U+0087)
    ESA = 135,
    /// **Character Tabulation Set** (U+0088)
    HTS = 136,
    /// **Character Tabulation With Justification** (U+0089)
    HTJ = 137,
    /// **Line Tabulation Set** (U+008A)
    VTS = 138,
    /// **Partial Line Forward** (U+008B)
    PLD = 139,
    /// **Partial Line Backward** (U+008C)
    PLU = 140,
    /// **Reverse Line Feed** (U+008D)
    RI = 141,
    /// **Single Shift Two** (U+008E)
    SS2 = 142,
    /// **Single Shift Three** (U+008F)
    SS3 = 143,
    /// **Device Control String** (U+0090)
    DCS = 144,
    /// **Private Use One** (U+0091)
    PU1 = 145,
    /// **Private Use Two** (U+0092)
    PU2 = 146,
    /// **Set Transmit State** (U+0093)
    STS = 147,
    /// **Cancel Character** (U+0094)
    CCH = 148,
    /// **Message Waiting** (U+0095)
    MW = 149,
    /// **Start of Guarded Area** (U+0096)
    SPA = 150,
    /// **End of Guarded Area** (U+0097)
    EPA = 151,
    /// **Start of String** (U+0098)
    SOS = 152,
    /// **Single Character Introducer** (U+0099)
    SCI = 153,
    /// **Control Sequence Introducer** (U+009A)
    CSI = 154,
    /// **String Terminator** (U+009B)
    ST = 155,
    /// **Operating System Command** (U+009C)
    OSC = 156,
    /// **Privacy Message** (U+009D)
    PM = 157,
    /// **Application Program Command** (U+009E)
    APC = 158,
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
        if b <= 31 || (127..=158).contains(&b) {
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

    #[inline]
    pub const fn is_c0(self) -> bool {
        let byte = self as u8;
        (0..=31).contains(&byte) || byte == 127
    }
    #[inline]
    pub const fn is_c1(self) -> bool {
        (128..=158).contains(&(self as u8))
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

const impl PartialOrd<u8> for Control {
    fn partial_cmp(&self, other: &u8) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(&self.to_u8(), other)
    }
}

const impl PartialOrd<Control> for u8 {
    fn partial_cmp(&self, other: &Control) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(self, &other.to_u8())
    }
}

const impl PartialOrd<char> for Control {
    fn partial_cmp(&self, other: &char) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(self, &(*other as u8))
    }
}

const impl PartialOrd<Control> for char {
    fn partial_cmp(&self, other: &Control) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(&(*self as u8), other)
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
*/
