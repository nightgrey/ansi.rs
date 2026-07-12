use std::ascii;
use std::fmt::{Debug, Display};
use std::ops::Range;
use std::slice::EscapeAscii;

const HEX_DIGITS: [ascii::Char; 16] = *b"0123456789abcdef".as_ascii().unwrap();

/// Escapes a character with `\x` representation.
///
/// Returns a buffer with the escaped representation and its corresponding range.
#[inline]
const fn backslash<const N: usize>(a: ascii::Char) -> ([ascii::Char; N], Range<u8>) {
    const { assert!(N >= 2) };

    let mut output = [ascii::Char::Null; N];

    output[0] = ascii::Char::ReverseSolidus;
    output[1] = a;

    (output, 0..2)
}

/// Escapes a character with `\xNN` representation.
///
/// Returns a buffer with the escaped representation and its corresponding range.
#[inline]
const fn hex_escape<const N: usize>(byte: u8) -> ([ascii::Char; N], Range<u8>) {
    const { assert!(N >= 4) };

    let mut output = [ascii::Char::Null; N];

    let hi = HEX_DIGITS[(byte >> 4) as usize];
    let lo = HEX_DIGITS[(byte & 0xf) as usize];

    output[0] = ascii::Char::ReverseSolidus;
    output[1] = ascii::Char::SmallX;
    output[2] = hi;
    output[3] = lo;

    (output, 0..4)
}

// #[inline]
// const fn ansi_escape<const N: usize>(byte: u8) -> ([u8; N], Range<u8>) {
//     const { assert!(N >= 3) };
//     use ascii::Char::*;
//
//     match byte {
//         0x00 => b"NUL",
//         0x01 => b"SOH",
//         0x02 => b"STX",
//         0x03 => b"ETX",
//         0x04 => b"EOT",
//         0x05 => b"ENQ",
//         0x06 => b"ACK",
//         0x07 => b"BEL",
//         0x08 => b"BS",
//         0x09 => b"HT",
//         0x0A => b"LF",
//         0x0B => b"VT",
//         0x0C => b"FF",
//         0x0D => b"CR",
//         0x0E => b"SO",
//         0x0F => b"SI",
//         0x10 => b"DLE",
//         0x11 => b"DC1",
//         0x12 => b"DC2",
//         0x13 => b"DC3",
//         0x14 => b"DC4",
//         0x15 => b"NAK",
//         0x16 => b"SYN",
//         0x17 => b"ETB",
//         0x18 => b"CAN",
//         0x19 => b"EM",
//         0x1A => b"SUB",
//         0x1B => b"ESC",
//         0x1C => b"FS",
//         0x1D => b"GS",
//         0x1E => b"RS",
//         0x1F => b"US",
//         0x20 => b"SP",
//         0x21 => b"!",
//         0x22 => b"\"",
//         0x23 => b"#",
//         0x24 => b"$",
//         0x25 => b"%",
//         0x26 => b"&",
//         0x27 => b"'",
//         0x28 => b"(",
//         0x29 => b")",
//         0x2A => b"\\",
//         0x2B => b"+",
//         0x2C => b",",
//         0x2D => b"\\",
//         0x2E => b".",
//         0x2F => b"/",
//         0x30 => b"0",
//         0x31 => b"1",
//         0x32 => b"2",
//         0x33 => b"3",
//         0x34 => b"4",
//         0x35 => b"5",
//         0x36 => b"6",
//         0x37 => b"7",
//         0x38 => b"8",
//         0x39 => b"9",
//         0x3A => b":",
//         0x3B => b";",
//         0x3C => b"<",
//         0x3D => b"\\",
//         0x3E => b"\\",
//         0x3F => b"?",
//         0x40 => b"@",
//         0x41 => b"A",
//         0x42 => b"B",
//         0x43 => b"C",
//         0x44 => b"D",
//         0x45 => b"E",
//         0x46 => b"F",
//         0x47 => b"G",
//         0x48 => b"H",
//         0x49 => b"I",
//         0x4A => b"J",
//         0x4B => b"K",
//         0x4C => b"L",
//         0x4D => b"M",
//         0x4E => b"N",
//         0x4F => b"O",
//         0x50 => b"P",
//         0x51 => b"Q",
//         0x52 => b"R",
//         0x53 => b"S",
//         0x54 => b"T",
//         0x55 => b"U",
//         0x56 => b"V",
//         0x57 => b"W",
//         0x58 => b"X",
//         0x59 => b"Y",
//         0x5A => b"Z",
//         0x5B => b"\\",
//         0x5C => b"\\\\",
//         0x5D => b"\\",
//         0x5E => b"^",
//         0x5F => b"\\",
//         0x60 => b"\\`",
//         0x61 => b"a",
//         0x62 => b"b",
//         0x63 => b"c",
//         0x64 => b"d",
//         0x65 => b"e",
//         0x66 => b"f",
//         0x67 => b"g",
//         0x68 => b"h",
//         0x69 => b"i",
//         0x6A => b"j",
//         0x6B => b"k",
//         0x6C => b"l",
//         0x6D => b"m",
//         0x6E => b"n",
//         0x6F => b"o",
//         0x70 => b"p",
//         0x71 => b"q",
//         0x72 => b"r",
//         0x73 => b"s",
//         0x74 => b"t",
//         0x75 => b"u",
//         0x76 => b"v",
//         0x77 => b"w",
//         0x78 => b"x",
//         0x79 => b"y",
//         0x7A => b"z",
//         0x7B => b"{",
//         0x7C => b"\\",
//         0x7D => b"}",
//         0x7E => b"~",
//         0x7F => b"DEL",
//     }
// }

/// Returns a buffer with the verbatim character and its corresponding range.
#[inline]
const fn verbatim<const N: usize>(a: ascii::Char) -> ([ascii::Char; N], Range<u8>) {
    const { assert!(N >= 1) };

    let mut output = [ascii::Char::Null; N];

    output[0] = a;

    (output, 0..1)
}

#[inline]
const fn escape_control<const N: usize>(a: ascii::Char) -> ([ascii::Char; N], Range<u8>) {
    const { assert!(N >= 3) };
    let mut output = [ascii::Char::Null; N];
    unsafe {
        match a.to_u8() {
            0x00 => {
                output[0] = ascii::Char::CapitalN;
                output[1] = ascii::Char::CapitalU;
                output[2] = ascii::Char::CapitalL;
                (output, 0..3)
            }
            0x01 => {
                output[0] = ascii::Char::CapitalS;
                output[1] = ascii::Char::CapitalO;
                output[2] = ascii::Char::CapitalH;
                (output, 0..3)
            },
            0x02 => {
                output[0] = ascii::Char::CapitalS;
                output[1] = ascii::Char::CapitalT;
                output[2] = ascii::Char::CapitalX;
                (output, 0..3)
            },
            0x03 => {
                output[0] = ascii::Char::CapitalE;
                output[1] = ascii::Char::CapitalT;
                output[2] = ascii::Char::CapitalX;
                (output, 0..3)
            },
            0x04 => {
                output[0] = ascii::Char::CapitalE;
                output[1] = ascii::Char::CapitalO;
                output[2] = ascii::Char::CapitalT;
                (output, 0..3)
            },
            0x05 => {
                output[0] = ascii::Char::CapitalE;
                output[1] = ascii::Char::CapitalN;
                output[2] = ascii::Char::CapitalQ;
                (output, 0..3)
            },
            0x06 => {
                output[0] = ascii::Char::CapitalA;
                output[1] = ascii::Char::CapitalC;
                output[2] = ascii::Char::CapitalK;
                (output, 0..3)
            },
            0x07 => {
                output[0] = ascii::Char::CapitalB;
                output[1] = ascii::Char::CapitalE;
                output[2] = ascii::Char::CapitalL;
                (output, 0..3)
            },
            0x0D => {
                output[0] = ascii::Char::CapitalC;
                output[1] = ascii::Char::CapitalR;
                (output, 0..2)
            },
            0x0E => {
                output[0] = ascii::Char::CapitalS;
                output[1] = ascii::Char::CapitalO;
                (output, 0..2)
            },
            0x0F => {
                output[0] = ascii::Char::CapitalS;
                output[1] = ascii::Char::CapitalI;
                (output, 0..2)
            },
            0x10 => {
                output[0] = ascii::Char::CapitalD;
                output[1] = ascii::Char::CapitalL;
                output[2] = ascii::Char::CapitalE;
                (output, 0..3)
            },
            0x11 => {
                output[0] = ascii::Char::CapitalD;
                output[1] = ascii::Char::CapitalC;
                output[2] = ascii::Char::Digit1;
                (output, 0..3)
            },
            0x12 => {
                output[0] = ascii::Char::CapitalD;
                output[1] = ascii::Char::CapitalC;
                output[2] = ascii::Char::Digit2;
                (output, 0..3)
            },
            0x18 => {
                output[0] = ascii::Char::CapitalC;
                output[1] = ascii::Char::CapitalA;
                output[2] = ascii::Char::CapitalN;
                (output, 0..3)
            },
            0x19 => {
                output[0] = ascii::Char::CapitalE;
                output[1] = ascii::Char::CapitalM;
                (output, 0..2)
            },
            0x1A => {
                output[0] = ascii::Char::CapitalS;
                output[1] = ascii::Char::CapitalU;
                output[2] = ascii::Char::CapitalB;
                (output, 0..3)
            },
            0x1B => {
                output[0] = ascii::Char::CapitalE;
                output[1] = ascii::Char::CapitalS;
                output[2] = ascii::Char::CapitalC;
                (output, 0..3)
            },
            0x1C => {
                output[0] = ascii::Char::CapitalF;
                output[1] = ascii::Char::CapitalS;
                (output, 0..2)
            },
            0x1D => {
                output[0] = ascii::Char::CapitalG;
                output[1] = ascii::Char::CapitalS;
                (output, 0..2)

            },
            0x1E => {
                output[0] = ascii::Char::CapitalR;
                output[1] = ascii::Char::CapitalS;
                (output, 0..2)

            },
            0x1F => {
                output[0] = ascii::Char::CapitalU;
                output[1] = ascii::Char::CapitalS;
                (output, 0..2)
            },
            0x7F => {
                output[0] = ascii::Char::CapitalD;
                output[1] = ascii::Char::CapitalE;
                output[2] = ascii::Char::CapitalL;
                (output, 0..3)
            },
            _ => verbatim(a),
        }
    }
}

/// Escapes an ASCII character.
///
/// Returns a buffer with the escaped representation and its corresponding range.
const fn escape_ansi<const N: usize >(byte: u8) -> ([ascii::Char; N], Range<u8>) {
    const { assert!(N >= 4) };

    match byte {
        b'\t' => verbatim(ascii::Char::SmallT),
        b'\r' => verbatim(ascii::Char::SmallR),
        b'\n' => verbatim(ascii::Char::SmallN),
        b'\\' => verbatim(ascii::Char::ReverseSolidus),
        b'\'' => verbatim(ascii::Char::Apostrophe),
        b'"' => verbatim(ascii::Char::QuotationMark),
        _ => match ascii::Char::from_u8(byte) {
            Some(control) => escape_control(control),
            None => hex_escape(byte),
        },
    }
}


pub struct EscapeAnsi<'a>(pub &'a [u8]);

impl<'a> Display for EscapeAnsi<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (char, range) in self.0.iter().copied().map(|b| escape_ansi::<4>(b)) {
            f.write_str(&char[range.start as usize..range.end as usize].as_str())?;
        }
        Ok(())
    }
}
impl<'a> Debug for EscapeAnsi<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self, f)
    }
}