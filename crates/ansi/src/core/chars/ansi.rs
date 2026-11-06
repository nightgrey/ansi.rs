use derive_more::FromStrError;
use maybe::Maybe;
use maybe::MaybeConst;
use std::ascii;
use std::fmt;
use std::marker::Destruct;
use thiserror::Error;

/// Classifies a byte by its role in the ANSI sequence grammar (ground,
/// string data, prefix, parameter, intermediate, final, terminator).
pub const trait AnsiChar {
    /// Returns `true` if the value is in the ANSI ground range.
    ///
    /// `Ground` characters are the only ones that can appear outside of sequences.
    fn is_ansi_ground(&self) -> bool;

    /// Returns `true` if the value is in the ANSI OSC data range.
    ///
    /// OSC data characters are used in Operating System Command (OSC) sequences.
    fn is_ansi_osc_data(&self) -> bool;

    /// Returns `true` if the value is in the ANSI DCS data range.
    ///
    /// DCS data characters are used in Device Control String (DCS) sequences.
    fn is_ansi_dcs_data(&self) -> bool;

    /// Returns `true` if the value is in the ANSI prefix range.
    ///
    /// Prefix characters are used to introduce sequences.
    fn is_ansi_prefix(&self) -> bool;

    /// Returns `true` if the value is in the ANSI parameter range.
    ///
    /// Parameter characters are used to specify parameters for sequences.
    fn is_ansi_params(&self) -> bool;

    /// Returns `true` if the value is in the ANSI intermediate range.
    ///
    /// Intermediate characters are used to provide additional information for sequences.
    fn is_ansi_intermediates(&self) -> bool;

    /// Returns `true` if the value is in the ANSI final range.
    ///
    /// Final characters are used to terminate sequences.
    fn is_ansi_final(&self) -> bool;

    /// Returns `true` if the value is in the ANSI string terminator range.
    ///
    /// String terminator characters are used to terminate data sequences.
    fn is_ansi_st(&self) -> bool;
}

/// A sequence of ANSI characters, viewable as raw bytes or a string.
pub const trait AnsiChars {
    fn as_bytes(&self) -> &[u8];
    fn as_str(&self) -> &str;
}

impl AnsiChar for u8 {
    #[inline]
    fn is_ansi_ground(&self) -> bool {
        (0x21..=0xFF).contains(self)
    }

    #[inline]
    fn is_ansi_osc_data(&self) -> bool {
        (0x20..=0xFF).contains(self)
    }

    #[inline]
    fn is_ansi_dcs_data(&self) -> bool {
        (0x20..=0x7E).contains(self) || (0x80..=0xFF).contains(self)
    }

    #[inline]
    fn is_ansi_prefix(&self) -> bool {
        (0x3C..=0x7E).contains(self)
    }

    #[inline]
    fn is_ansi_params(&self) -> bool {
        (0x30..=0x3F).contains(self)
    }

    #[inline]
    fn is_ansi_intermediates(&self) -> bool {
        (0x20..=0x2F).contains(self)
    }

    #[inline]
    fn is_ansi_final(&self) -> bool {
        (0x30..=0x7E).contains(self)
    }

    #[inline]
    fn is_ansi_st(&self) -> bool {
        (0x1B..=0x5C).contains(self)
    }
}

impl AnsiChar for char {
    #[inline]
    fn is_ansi_ground(&self) -> bool {
        (0x21..=0xFF).contains(&(*self as u8))
    }

    #[inline]
    fn is_ansi_osc_data(&self) -> bool {
        (0x20..=0xFF).contains(&(*self as u8))
    }

    #[inline]
    fn is_ansi_dcs_data(&self) -> bool {
        (0x20..=0x7E).contains(&(*self as u8)) || (0x80..=0xFF).contains(&(*self as u8))
    }

    fn is_ansi_prefix(&self) -> bool {
        (0x3C..=0x7E).contains(&(*self as u8))
    }

    fn is_ansi_params(&self) -> bool {
        (0x30..=0x3F).contains(&(*self as u8))
    }

    fn is_ansi_intermediates(&self) -> bool {
        (0x20..=0x2F).contains(&(*self as u8))
    }

    fn is_ansi_final(&self) -> bool {
        (0x30..=0x7E).contains(&(*self as u8))
    }

    fn is_ansi_st(&self) -> bool {
        (0x1B..=0x5C).contains(&(*self as u8))
    }
}

#[macro_export]
macro_rules! ansi_char {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($body:tt)*
        },
        $range:expr,
        $pat:pat
    ) => {
        #[doc = concat!(stringify!($name), " character (", stringify!($pat), ")")]
        $(#[$meta])*
        #[derive(Copy, Hash)]
        #[derive_const(Clone, Eq, PartialEq, Ord, PartialOrd, MaybeConst)]
        #[repr(u8)]
        $vis enum $name {
            None,
            $($body)*
        }

        impl $name {
            #[doc = concat!("Returns `true` if the value is in the ", stringify!($pat), " range.")]
            #[inline]
            pub const fn matches(value: u8) -> bool {
                // Call the closure
                $range(value)
            }

            #[inline]
            pub fn new(value: impl TryInto<Self> + Destruct) -> Self {
                Self::new_or(value, Self::None)
            }

            #[inline]
            pub fn new_or(value: impl TryInto<Self> + Destruct, default: Self) -> Self {
                value.try_into().unwrap_or(default)
            }

            #[inline]
            pub const fn try_from_u8(b: u8) -> Option<Self> {
                if Self::matches(b) {
                    // SAFETY: Just checked that `b` is in-range
                    Some(unsafe { Self::from_u8_unchecked(b) })
                } else {
                    None
                }
            }

            /// Creates a character from the byte `b`, or returns `Self::None`.
            #[inline]
            pub const fn from_u8(b: u8) -> Self {
                if Self::matches(b) {
                    // SAFETY: Just checked that `b` is in-range
                    (unsafe { Self::from_u8_unchecked(b) })
                } else {
                    Self::None
                }
            }

            /// Creates a character from the byte `b`, without checking whether it's valid.
            ///
            /// # Safety
            ///
            /// `b` must be in the valid range, or else this is UB.
            #[inline]
            pub const unsafe fn from_u8_unchecked(b: u8) -> Self {
                // SAFETY: Our safety precondition is that `b` is in-range.
                unsafe { std::mem::transmute(b) }
            }

            #[inline]
            pub const fn try_from_char(b: char) -> Option<Self> {
                Self::try_from_u8(b as u8)
            }

            /// Creates a character from the byte `b` or returns `Self::None`.
            #[inline]
            pub const fn from_char(b: char) -> Self {
                Self::from_u8(b as u8)
            }

            #[inline]
            pub const unsafe fn from_char_unchecked(b: char) -> Self {
                Self::from_u8_unchecked(b as u8)
            }

            /// Gets this character as a `char` Unicode Scalar Value.
            #[inline]
            pub const fn to_char(self) -> char {
                self as u8 as char
            }

            /// Gets this character as a byte.
            #[inline]
            pub const fn to_u8(self) -> u8 {
                self as u8
            }

            /// Views this character as a one-code-unit UTF-8 `str`.
            #[inline]
            pub const fn as_str(&self) -> &str {
                unsafe { std::mem::transmute::<&[Self], &str>(&[*self]) }
            }

            /// Makes a copy of the value in its upper case equivalent.
            #[must_use = "to uppercase the value in-place, use `make_uppercase()`"]
            #[inline]
            pub const fn to_uppercase(self) -> Self {
                let uppercase_byte = self.to_u8().to_ascii_uppercase();
                // SAFETY: Toggling the 6th bit won't convert ASCII to non-ASCII.
                unsafe { Self::from_u8_unchecked(uppercase_byte) }
            }

            /// Makes a copy of the value in its lower case equivalent.
            #[must_use = "to lowercase the value in-place, use `make_lowercase()`"]
            #[inline]
            pub const fn to_lowercase(self) -> Self {
                let lowercase_byte = self.to_u8().to_ascii_lowercase();
                // SAFETY: Setting the 6th bit won't convert ASCII to non-ASCII.
                unsafe { Self::from_u8_unchecked(lowercase_byte) }
            }

            /// Checks that two values are a case-insensitive match.
            #[inline]
            pub const fn eq_ignore_case(self, other: Self) -> bool {
                self.to_u8().to_ascii_lowercase() == other.to_u8().to_ascii_lowercase()
            }

            /// Converts this value to its upper case equivalent in-place.
            #[inline]
            pub const fn make_uppercase(&mut self) {
                *self = self.to_uppercase();
            }

            /// Converts this value to its lower case equivalent in-place.
            #[inline]
            pub const fn make_lowercase(&mut self) {
                *self = self.to_lowercase();
            }

            /// Checks if the value is an alphabetic character.
            #[must_use]
            #[inline]
            pub const fn is_alphabetic(self) -> bool {
                self.to_u8().is_ascii_alphabetic()
            }

            /// Checks if the value is an uppercase character.
            #[must_use]
            #[inline]
            pub const fn is_uppercase(self) -> bool {
                self.to_u8().is_ascii_uppercase()
            }

            /// Checks if the value is a lowercase character.
            #[must_use]
            #[inline]
            pub const fn is_lowercase(self) -> bool {
                self.to_u8().is_ascii_lowercase()
            }

            /// Checks if the value is an alphanumeric character.
            #[must_use]
            #[inline]
            pub const fn is_alphanumeric(self) -> bool {
                self.to_u8().is_ascii_alphanumeric()
            }

            /// Checks if the value is a decimal digit.
            #[must_use]
            #[inline]
            pub const fn is_digit(self) -> bool {
                self.to_u8().is_ascii_digit()
            }

            /// Checks if the value is a hexadecimal digit.
            #[must_use]
            #[inline]
            pub const fn is_hexdigit(self) -> bool {
                self.to_u8().is_ascii_hexdigit()
            }

            /// Checks if the value is a punctuation or symbol character.
            #[must_use]
            #[inline]
            pub const fn is_punctuation(self) -> bool {
                self.to_u8().is_ascii_punctuation()
            }

            /// Checks if the value is a graphic character.
            #[must_use]
            #[inline]
            pub const fn is_graphic(self) -> bool {
                self.to_u8().is_ascii_graphic()
            }

            /// Checks if the value is a whitespace character.
            #[must_use]
            #[inline]
            pub const fn is_whitespace(self) -> bool {
                self.to_u8().is_ascii_whitespace()
            }

            /// Checks if the value is a control character.
            #[must_use]
            #[inline]
            pub const fn is_control(self) -> bool {
                self.to_u8().is_ascii_control()
            }

            /// Returns an iterator that produces an escaped version of a character.
            #[must_use = "this returns the escaped character as an iterator, \
                          without modifying the original"]
            #[inline]
            pub fn escape_ascii(self) -> ascii::EscapeDefault {
                ascii::escape_default(self.to_u8())
            }
        }

        // Integer and char conversions
        const impl From<$name> for u8 {
            #[inline]
            fn from(chr: $name) -> u8 {
                chr as u8
            }
        }
        const impl From<$name> for u16 {
            #[inline]
            fn from(chr: $name) -> u16 {
                chr as u8 as u16
            }
        }
        const impl From<$name> for u32 {
            #[inline]
            fn from(chr: $name) -> u32 {
                chr as u8 as u32
            }
        }
        const impl From<$name> for u64 {
            #[inline]
            fn from(chr: $name) -> u64 {
                chr as u8 as u64
            }
        }
        const impl From<$name> for u128 {
            #[inline]
            fn from(chr: $name) -> u128 {
                chr as u8 as u128
            }
        }
        const impl From<$name> for char {
            #[inline]
            fn from(chr: $name) -> char {
                chr as u8 as char
            }
        }

        const impl Default for $name {
            fn default() -> Self {
                Self::None
            }
        }

        const impl From<$name> for Option<char> {
            fn from(value: $name) -> Self {
                match value {
                    $name::None => None,
                    _ => Some(value.to_char()),
                }
            }
        }

        const impl From<$name> for Option<u8> {
            fn from(value: $name) -> Self {
                match value {
                    $name::None => None,
                    _ => Some(value.to_u8()),
                }
            }
        }

        const impl TryFrom<char> for $name {
            type Error = ParseAnsiCharError;

            fn try_from(value: char) -> Result<Self, Self::Error> {
                Self::try_from_char(value).ok_or(ParseAnsiCharError::Invalid)
            }
        }

        const impl TryFrom<u8> for $name {
            type Error = ParseAnsiCharError;

            fn try_from(value: u8) -> Result<Self, Self::Error> {
                Self::try_from_u8(value).ok_or(ParseAnsiCharError::Invalid)
            }
        }

        const impl PartialEq<u8> for $name {
            #[inline]
            fn eq(&self, other: &u8) -> bool {
                self.to_u8() == *other
            }
        }

        const impl PartialEq<$name> for u8 {
            #[inline]
            fn eq(&self, other: &$name) -> bool {
                *self == other.to_u8()
            }
        }

        const impl PartialEq<char> for $name {
            #[inline]
            fn eq(&self, other: &char) -> bool {
                match $name::try_from_char(*other) {
                    Some(c) => *self == c,
                    None => false,
                }
            }
        }

        const impl PartialEq<$name> for char {
            #[inline]
            fn eq(&self, other: &$name) -> bool {
                match $name::try_from_char(*self) {
                    Some(c) => c == *other,
                    None => false,
                }
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let name = stringify!($name);

                if self.is_none() {
                    return write!(f, "{}::None", name);
                }

                f.debug_tuple(name).field(&self.to_char()).finish()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.to_char(), f)
            }
        }


        const impl AnsiChars for &[$name] {
            #[inline]
            fn as_bytes(&self) -> &[u8] {
                unsafe { std::mem::transmute(*self) }
            }

            #[inline]
            fn as_str(&self) -> &str {
                unsafe { std::mem::transmute(*self) }
            }
        }

        const impl AnsiChar for $name {
            #[inline]
            fn is_ansi_ground(&self) -> bool {
                Self::matches(self.to_u8())
            }

            #[inline]
            fn is_ansi_osc_data(&self) -> bool {
                Self::matches(self.to_u8())
            }

            #[inline]
            fn is_ansi_dcs_data(&self) -> bool {
                Self::matches(self.to_u8())
            }

            #[inline]
            fn is_ansi_prefix(&self) -> bool {
                Self::matches(self.to_u8())
            }

            #[inline]
            fn is_ansi_params(&self) -> bool {
                Self::matches(self.to_u8())
            }

            #[inline]
            fn is_ansi_intermediates(&self) -> bool {
                Self::matches(self.to_u8())
            }

            #[inline]
            fn is_ansi_final(&self) -> bool {
                Self::matches(self.to_u8())
            }

            #[inline]
            fn is_ansi_st(&self) -> bool {
                Self::matches(self.to_u8())
            }
        }
    };
}

ansi_char!(
    pub enum Inter {
        /// U+0020
        Space = 32,
        /// U+0021
        ExclamationMark = 33,
        /// U+0022
        QuotationMark = 34,
        /// U+0023
        NumberSign = 35,
        /// U+0024
        DollarSign = 36,
        /// U+0025
        PercentSign = 37,
        /// U+0026
        Ampersand = 38,
        /// U+0027
        Apostrophe = 39,
        /// U+0028
        LeftParenthesis = 40,
        /// U+0029
        RightParenthesis = 41,
        /// U+002A
        Asterisk = 42,
        /// U+002B
        PlusSign = 43,
        /// U+002C
        Comma = 44,
        /// U+002D
        HyphenMinus = 45,
        /// U+002E
        FullStop = 46,
        /// U+002F
        Solidus = 47,
    },
    const |b| (0x20..=0x2F).contains(&b),
    0x20..=0x2F
);

ansi_char!(
    pub enum Prefix {
        /// U+003C
        LessThanSign = 60,
        /// U+003D
        EqualsSign = 61,
        /// U+003E
        GreaterThanSign = 62,
        /// U+003F
        QuestionMark = 63,
    },
    const |b| (0x3C..=0x3F).contains(&b),
    0x3C..=0x3F
);

ansi_char!(
    ///
    /// The two bytes of a 7-bit string terminator (`ST` = `ESC \`),
    /// per ECMA-48. OSC/DCS strings may also end in BEL, CAN or SUB;
    /// those are single control bytes and are not `St`s.
    ///
    /// The match range is exactly these two bytes, not the span between
    /// them — the enum is sparse, so a wider range would let
    /// `from_u8_unchecked` mint invalid values.
    pub enum St {
        /// U+001B
        Escape = 27,
        /// U+005C
        ReverseSolidus = 92,
    },
    const |b| b == 0x1B || b == 0x5C,
    0x1B | 0x5C
);

ansi_char!(
    ///
    /// The final byte terminates an ESC or CSI sequence; per ECMA-48 both
    /// use the range `0x40..=0x7E`. OSC/DCS strings end in a string
    /// terminator (BEL or ESC `\`) instead of a final byte; those are
    /// covered here too via the `Escape`/`ReverseSolidus` variants.
    ///
    /// `Final` covers all.
    ///
    /// To differentiate, use [`Final::is_csi`], [`Final::is_esc`], [`Final::is_osc`] and [`Final::is_dcs`].
    /// To match, use [`Final::matches_csi`], [`Final::matches_esc`], [`Final::matches_osc`] and [`Final::matches_dcs`].
    pub enum Final {
        /// U+0030
        Zero = 48,
        /// U+0031
        One = 49,
        /// U+0032
        Two = 50,
        /// U+0033
        Three = 51,
        /// U+0034
        Four = 52,
        /// U+0035
        Five = 53,
        /// U+0036
        Six = 54,
        /// U+0037
        Seven = 55,
        /// U+0038
        Eight = 56,
        /// U+0039
        Nine = 57,
        /// U+0040
        CommercialAt = 64,
        /// U+0041
        CapitalA = 65,
        /// U+0042
        CapitalB = 66,
        /// U+0043
        CapitalC = 67,
        /// U+0044
        CapitalD = 68,
        /// U+0045
        CapitalE = 69,
        /// U+0046
        CapitalF = 70,
        /// U+0047
        CapitalG = 71,
        /// U+0048
        CapitalH = 72,
        /// U+0049
        CapitalI = 73,
        /// U+004A
        CapitalJ = 74,
        /// U+004B
        CapitalK = 75,
        /// U+004C
        CapitalL = 76,
        /// U+004D
        CapitalM = 77,
        /// U+004E
        CapitalN = 78,
        /// U+004F
        CapitalO = 79,
        /// U+0050
        CapitalP = 80,
        /// U+0051
        CapitalQ = 81,
        /// U+0052
        CapitalR = 82,
        /// U+0053
        CapitalS = 83,
        /// U+0054
        CapitalT = 84,
        /// U+0055
        CapitalU = 85,
        /// U+0056
        CapitalV = 86,
        /// U+0057
        CapitalW = 87,
        /// U+0058
        CapitalX = 88,
        /// U+0059
        CapitalY = 89,
        /// U+005A
        CapitalZ = 90,
        /// U+005B
        LeftSquareBracket = 91,
        /// U+005C
        ReverseSolidus = 92,
        /// U+005D
        RightSquareBracket = 93,
        /// U+005E
        CircumflexAccent = 94,
        /// U+005F
        LowLine = 95,
        /// U+0060
        GraveAccent = 96,
        /// U+0061
        SmallA = 97,
        /// U+0062
        SmallB = 98,
        /// U+0063
        SmallC = 99,
        /// U+0064
        SmallD = 100,
        /// U+0065
        SmallE = 101,
        /// U+0066
        SmallF = 102,
        /// U+0067
        SmallG = 103,
        /// U+0068
        SmallH = 104,
        /// U+0069
        SmallI = 105,
        /// U+006A
        SmallJ = 106,
        /// U+006B
        SmallK = 107,
        /// U+006C
        SmallL = 108,
        /// U+006D
        SmallM = 109,
        /// U+006E
        SmallN = 110,
        /// U+006F
        SmallO = 111,
        /// U+0070
        SmallP = 112,
        /// U+0071
        SmallQ = 113,
        /// U+0072
        SmallR = 114,
        /// U+0073
        SmallS = 115,
        /// U+0074
        SmallT = 116,
        /// U+0075
        SmallU = 117,
        /// U+0076
        SmallV = 118,
        /// U+0077
        SmallW = 119,
        /// U+0078
        SmallX = 120,
        /// U+0079
        SmallY = 121,
        /// U+007A
        SmallZ = 122,
        /// U+007B
        LeftCurlyBracket = 123,
        /// U+007C
        VerticalLine = 124,
        /// U+007D
        RightCurlyBracket = 125,
        /// U+007E
        Tilde = 126,

        /// U+001B
        Escape = 27,
    },
    const |b| (0x40..=0x7E).contains(&b),
    0x40..=0x7E
);

const impl Final {
    /// `true` if `b` is a valid ESC final byte (0x40–0x7E).
    #[inline]
    pub fn matches_esc(b: u8) -> bool {
        (0x40..=0x7E).contains(&b)
    }

    /// `true` if `b` is a valid CSI final byte (0x40–0x7E).
    #[inline]
    pub fn matches_csi(b: u8) -> bool {
        (0x40..=0x7E).contains(&b)
    }

    /// `true` if `b` is in the OSC string-terminator range.
    #[inline]
    pub fn matches_osc(b: u8) -> bool {
        (0x1B..=0x5C).contains(&b)
    }

    /// `true` if `b` is in the DCS string-terminator range.
    #[inline]
    pub fn matches_dcs(b: u8) -> bool {
        (0x1B..=0x5C).contains(&b)
    }

    /// `true` if this final byte can terminate an ESC sequence.
    #[inline]
    pub fn is_esc(self) -> bool {
        (0x40..=0x7E).contains(&self.to_u8())
    }

    /// `true` if this final byte can terminate a CSI sequence.
    #[inline]
    pub fn is_csi(self) -> bool {
        (0x40..=0x7E).contains(&self.to_u8())
    }

    /// `true` if this byte can terminate an OSC string.
    #[inline]
    pub fn is_osc(self) -> bool {
        (0x1B..=0x5C).contains(&self.to_u8())
    }

    /// `true` if this byte can terminate a DCS string.
    #[inline]
    pub fn is_dcs(self) -> bool {
        (0x1B..=0x5C).contains(&self.to_u8())
    }
}

impl From<St> for Final {
    #[inline]
    fn from(value: St) -> Self {
        match value {
            St::Escape => Self::Escape,
            St::ReverseSolidus => Self::ReverseSolidus,
            St::None => Self::None,
        }
    }
}

/// An error when parsing or appending ANSI sequence characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ParseAnsiCharError {
    #[error("Adding this character would overflow")]
    Overflow,
    #[error("Invalid character")]
    Invalid,
}

impl From<ParseAnsiCharError> for FromStrError {
    fn from(value: ParseAnsiCharError) -> Self {
        match value {
            ParseAnsiCharError::Overflow => {
                FromStrError::new("Adding this character would overflow")
            }
            ParseAnsiCharError::Invalid => FromStrError::new("Invalid character"),
        }
    }
}
