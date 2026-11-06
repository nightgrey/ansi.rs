use derive_more::{From, Into};
use maybe::Maybe;
use std::fmt;
use std::num::NonZeroU16;

/// A single parameter value in an ANSI control sequence.
///
/// The value may be omitted in the sequence (e.g. `CSI m`), which is a
/// first-class state: [`Param::None`] carries no value, and most accessors
/// let you supply the per-sequence default for it.
#[derive(Copy, Hash, Default, Into, From)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(transparent)]
pub struct Param(Option<NonZeroU16>);

impl Param {
    /// An omitted parameter (carries no value).
    #[allow(non_upper_case_globals)]
    pub const None: Self = Param(None);

    /// The largest representable value: the offset encoding stores
    /// `value + 1` in a [`NonZeroU16`], so `u16::MAX` itself is out of
    /// domain (and far beyond ECMA-48's 16383 cap anyway).
    pub const MAX: u16 = u16::MAX - 1;

    /// A present parameter with the given value; values above
    /// [`Param::MAX`] clamp to it.
    #[inline]
    #[allow(non_snake_case)]
    pub const fn Some(value: u16) -> Self {
        // Clamp into the encodable domain instead of overflowing.
        Param(NonZeroU16::new(value.saturating_add(1)))
    }

    /// The parameter's value, or `None` if it was omitted in the sequence.
    #[inline]
    pub const fn get(self) -> Option<u16> {
        match self.0 {
            Some(value) => Some(value.get().saturating_sub(1)),
            None => None,
        }
    }

    /// The parameter's value, or `default` if it was omitted.
    #[inline]
    pub const fn get_or(self, default: u16) -> u16 {
        self.get().unwrap_or(default)
    }

    /// The parameter's value, or `0` if it was omitted.
    #[inline]
    pub const fn get_or_default(self) -> u16 {
        self.get().unwrap_or_default()
    }
}

const impl Maybe for Param {
    #[allow(non_upper_case_globals)]
    const None: Self = Param(None);
}

impl From<u8> for Param {
    fn from(v: u8) -> Self {
        Param::Some(u16::from(v))
    }
}

impl From<i32> for Param {
    fn from(v: i32) -> Self {
        Param::Some(v as u16)
    }
}

const impl From<u16> for Param {
    fn from(v: u16) -> Self {
        Param::Some(v)
    }
}

const impl From<Option<u16>> for Param {
    fn from(v: Option<u16>) -> Self {
        v.map_or(Param::None, Param::Some)
    }
}

const impl From<Param> for u16 {
    fn from(val: Param) -> Self {
        val.get_or_default()
    }
}

const impl From<Param> for Option<u16> {
    fn from(val: Param) -> Self {
        val.get()
    }
}

const impl PartialEq<u16> for Param {
    #[inline]
    fn eq(&self, other: &u16) -> bool {
        self.get_or_default().eq(other)
    }
}

const impl PartialEq<Param> for u16 {
    #[inline]
    fn eq(&self, other: &Param) -> bool {
        PartialEq::eq(other, self)
    }
}

const impl PartialEq<&Param> for Param {
    #[inline]
    fn eq(&self, other: &&Param) -> bool {
        PartialEq::eq(*other, self)
    }
}

const impl PartialEq<Param> for &Param {
    #[inline]
    fn eq(&self, other: &Param) -> bool {
        PartialEq::eq(other, *self)
    }
}

const impl PartialOrd<u16> for Param {
    #[inline]
    fn partial_cmp(&self, other: &u16) -> Option<std::cmp::Ordering> {
        self.get_or_default().partial_cmp(other)
    }
}

const impl PartialOrd<Param> for u16 {
    #[inline]
    fn partial_cmp(&self, other: &Param) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(other, self)
    }
}

/// An omitted parameter renders as *empty* — `Display` is the wire format
/// (`CSI ;5m`), so this is what makes escape output round-trip. Use `Debug`
/// (`Param::None`) when you want omission visible.
impl fmt::Display for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(v) = self.get() {
            write!(f, "{v}")
        } else {
            Ok(())
        }
    }
}

impl fmt::Debug for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.get() {
            Some(v) => write!(f, "{v}"),
            None => write!(f, "None"),
        }
    }
}
