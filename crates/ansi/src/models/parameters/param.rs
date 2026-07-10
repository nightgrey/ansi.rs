use std::borrow::{Borrow, BorrowMut};
use std::fmt;
use std::num::NonZeroU16;
use bytemuck::{Pod, Zeroable};
use derive_more::{From, Into};
use maybe::Maybe;

/// Param
///
/// Represents an ANSI parameter with an optional value.
///
/// Internally, it is stored as `value + 1` in a `NonZeroU16`. Zero therefore means `None`. The
/// benefit is that `size_of::<Param>() == 2`.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Default, Into, From)]
#[repr(transparent)]
pub struct Param(Option<NonZeroU16>);

const impl Param {
    #[allow(non_upper_case_globals)]
    pub const None: Self = Param(None);

    #[inline]
    pub fn new(v: u16) -> Self {
        Param(NonZeroU16::new(v))
    }

    #[inline]
    pub fn get(self) -> Option<u16> {
        self.0.map(NonZeroU16::get)
    }

    #[inline]
    pub fn get_or(self, default: u16) -> u16 {
        self.get().unwrap_or(default)
    }

    #[inline]
    pub fn get_or_default(self) -> u16 {
        self.get_or(0)
    }
}

unsafe impl Pod for Param {}

unsafe impl Zeroable for Param {}

const impl Maybe for Param {
    #[allow(non_upper_case_globals)]
    const None: Self = Param(None);
}

const impl From<u16> for Param {
    fn from(v: u16) -> Self {
        Param::new(v)
    }
}

const impl From<Option<u16>> for Param {
    fn from(v: Option<u16>) -> Self {
        v.map_or(Param::None, Param::new)
    }
}

const impl Into<u16> for Param {
    fn into(self) -> u16 {
        self.get_or_default()
    }
}

const impl Into<Option<u16>> for Param {
    fn into(self) -> Option<u16> {
        self.get()
    }
}

const impl AsRef<u16> for Param {
    #[inline]
    fn as_ref(&self) -> &u16 {
        unsafe { &*(&self.0 as *const Option<NonZeroU16> as *const u16) }
    }
}

const impl AsMut<u16> for Param {
    #[inline]
    fn as_mut(&mut self) -> &mut u16 {
        unsafe { &mut *(&mut self.0 as *mut Option<NonZeroU16> as *mut u16) }
    }
}

const impl Borrow<u16> for Param {
    #[inline]
    fn borrow(&self) -> &u16 {
        self.as_ref()
    }
}

const impl BorrowMut<u16> for Param {
    #[inline]
    fn borrow_mut(&mut self) -> &mut u16 {
        self.as_mut()
    }
}

const impl PartialEq<u16> for Param {
    #[inline]
    fn eq(&self, other: &u16) -> bool {
        PartialEq::eq(self.as_ref(), other)
    }
}

const impl PartialEq<Param> for u16 {
    #[inline]
    fn eq(&self, other: &Param) -> bool {
        PartialEq::eq(self, other.as_ref())
    }
}

const impl PartialEq<&Param> for Param {
    #[inline]
    fn eq(&self, other: &&Param) -> bool {
        PartialEq::eq(self.as_ref(), other.as_ref())
    }
}

const impl PartialEq<Param> for &Param {
    #[inline]
    fn eq(&self, other: &Param) -> bool {
        PartialEq::eq(self.as_ref(), other.as_ref())
    }
}

const impl PartialOrd<u16> for Param {
    #[inline]
    fn partial_cmp(&self, other: &u16) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(self.as_ref(), other)
    }
}

const impl PartialOrd<Param> for u16 {
    #[inline]
    fn partial_cmp(&self, other: &Param) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(other.as_ref(), self)
    }
}

impl fmt::Display for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.get() {
            Some(v) => write!(f, "{v}"),
            None => Ok(()),
        }
    }
}

impl fmt::Debug for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.get() {
            Some(v) => write!(f, "Param({v})"),
            None => write!(f, "Param::None"),
        }
    }
}