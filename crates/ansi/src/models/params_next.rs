use std::borrow::{Borrow, BorrowMut};
use std::fmt;
use std::fmt::{Debug, Display};
use derive_more::{Deref, DerefMut, From, Into, IntoIterator};
use std::num::NonZeroU16;
use std::ops::{Index, IndexMut};
use std::slice::SliceIndex;
use std::str::FromStr;
use maybe::Maybe;
use utils::{Nested, NestedConstructor, NestedIndex, NestedIndexMut, NestedIter, NestedMut, NestedSlice, NestedVec};
use bytemuck::{Pod, Zeroable};
use thiserror::Error;
use crate::parser::State;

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

/// Owned CSR container: `38:2:255:0:0;1` becomes
///
///   values:  [38, 2, 255, 0, 0, 1]
///   offsets: [0, 5, 6]
///
/// Group i = values[offsets[i] as usize .. offsets[i+1] as usize].
#[derive(Clone, Default, PartialEq, Eq, Into, From, IntoIterator)]
pub struct Parameters<const N: usize = 2>(NestedVec<Param, N, N>);

impl<const N: usize> Parameters<N> {
    #[inline]
    pub fn new() -> Self {
        Self(NestedVec::new())
    }

    #[inline]
    /// Creates a `NestedVec` with the specified capacity for total elements.
    /// The `starts` array will have `capacity + 1` entries (one more than elements).
    pub fn with_capacity(capacity: usize) -> Self {
        Self(NestedVec::with_capacity(capacity))
    }

    #[inline]
    pub fn from_values<P>(values: impl IntoIterator<Item = P>) -> Self
    where
        P: Into<Param>,
    {
        Self(NestedVec::from_values(values.into_iter().map(Into::into)))
    }

    /// Build from grouped values, e.g. `Params::from_groups([&[38, 2, 255, 0, 0][..], &[1]])`.
    pub fn from_groups<'a, I, P>(groups: I) -> Self
    where
        I: IntoIterator<Item = &'a [P]>,
        P: Into<Param> + Copy + 'a,
    {
        let mut params = Self::new();
        for group in groups {
            params.push(group.into_iter().map(|&v| v.into()));
        }
        params
    }

    #[inline]
    fn push<P>(&mut self, items: impl IntoIterator<Item = P>) where P: Into<Param> {
        self.0.push(items.into_iter().map(Into::into));
    }

    #[inline]
    fn push_one<P>(&mut self, val: P) where P: Into<Param> {
        self.0.push_one(val.into());
    }

    #[inline]
    fn extend<P>(&mut self, iter: impl IntoIterator<Item = P>) where P: Into<Param> {
        self.0.extend(iter.into_iter().map(Into::into));
    }

    #[inline]
    fn extend_one<P>(&mut self, item: P) where P: Into<Param> {
       self.0.extend_one(item.into());
    }

    #[inline]
    fn get(&self, index: usize) -> Option<u16> {
        self.0.get_value(index).map(|p| p.get_or_default())
    }

    #[inline]
    fn get_or<I: SliceIndex<[Param], Output = Param>>(&self, index: I, default: u16) -> Option<u16> {
        self.0.get_value(index).map(|p| p.get_or(default))
    }

    #[inline]
    fn get_or_default<I: SliceIndex<[Param], Output = Param>>(&self, index: I) -> Option<u16> {
        self.0.get_value(index).map(|p| p.get_or_default())
    }

    #[inline]
    fn get_group<'a, I: NestedIndex<Param, Output<'a> = &'a [Param]>>(&'a self, index: I) -> Option<&'a [u16]> {
        self.0.get(index).map(|g| bytemuck::cast_slice(g))
    }

    #[inline]
    fn get_group_mut<'a, I: NestedIndexMut<Param, Output<'a> = &'a mut [Param]>>(&'a mut self, index: I) -> Option<&'a mut [u16]> {
        self.0.get_mut(index).map(|g| bytemuck::cast_slice_mut(g))
    }

    #[inline]
    pub fn as_slice(&self) -> &[u16] {
        bytemuck::cast_slice(self.0.values())
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [u16] {
        bytemuck::cast_slice_mut(self.0.values_mut())
    }

    #[inline]
    pub fn as_params(&self) -> Params<'_> {
        Params::from_parameters(self)
    }
}

impl<const N: usize> Index<usize> for Parameters<N> {
    type Output = u16;

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        bytemuck::cast_ref(&self.as_slice()[index])
    }
}

impl<const N: usize> IndexMut<usize> for Parameters<N> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        bytemuck::cast_mut(&mut self.as_mut_slice()[index])
    }
}

impl<const N: usize> fmt::Display for Parameters<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.as_params(), f)
    }
}

impl<const N: usize> fmt::Debug for Parameters<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.as_params(), f)
    }
}
/// Error returned by [`Parameters::from_str`]
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ParseParamsError {
    #[error("invalid byte at index {0}")]
    InvalidByte(usize),
    #[error("parameter value overflow at index {0}")]
    Overflow(usize),
}

impl<const N: usize> FromStr for Parameters<N> {
    type Err = ParseParamsError;

    /// Parses an ANSI-like parameter string.
    ///
    /// Examples:
    ///
    /// ```text
    /// 16:5:10;2;9;3:4
    /// ```
    ///
    /// Empty fields are parsed as zero:
    ///
    /// ```text
    /// "1;;2" => Main(1), Main(0), Main(2)
    /// "1::2" => Main(1), Sub(0), Sub(2)
    /// ```
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Ok(Self::new());
        }

        let bytes = s.as_bytes();
        let mut params = Self::with_capacity(1 + s
            .as_bytes()
            .iter()
            .filter(|&&byte| byte == b';' || byte == b':')
            .count());

        let mut state = State::CsiEntry;
        let mut i = 0;
        let mut current: Option<u16> = None;
        let mut in_group = false;

        while i < bytes.len() {
            let byte = bytes[i];
            let (new_state, _action) = state.transition(byte);

            if new_state != State::CsiParam {
                return Err(ParseParamsError::InvalidByte(i));
            }

            match byte {
                b'0'..=b'9' => {
                    let digit = (byte - b'0') as u16;
                    match current
                        .unwrap_or(0)
                        .checked_mul(10)
                        .and_then(|x| x.checked_add(digit))
                    {
                        Some(next) => current = Some(next),
                        None => return Err(ParseParamsError::Overflow(i)),
                    }
                }
                b':' => {
                    let value = current.take().unwrap_or(0);

                    if (in_group) {
                        params.extend_one((value));
                    } else {
                        params.push_one((value));
                    }

                    in_group = true;
                }
                b';' => {
                    match current.take() {
                        Some(value) => {
                            if (in_group) {
                                params.extend_one((value));
                            } else {
                                params.push_one((value));
                            }
                        }
                        // Trailing empty sub (`1:;`) defaults to 0 within the group.
                        None if in_group => params.extend_one((0)),
                        // Empty main (`;`, `1;;`) opens a fresh `[0]` group, so it
                        // is a *Main*, not a Sub.
                        None => params.push_one((0)),
                    }
                    in_group = false;
                }
                _ => {}
            }

            i += 1;
            state = new_state;
        }

        if let Some(value) = current {
            if (in_group) {
                params.extend_one((value));
            } else {
                params.push_one((value));
            }
        }

        Ok(params)
    }
}

#[derive(Clone, Default, PartialEq, Eq, Into, From, IntoIterator, Deref, DerefMut)]
pub struct Params<'a>(NestedSlice<'a, Param>);

impl<'a> Params<'a> {
    #[inline]
    pub fn from_parameters<const N: usize>(nested: &'a Parameters<N>) -> Self {
        Self(NestedSlice::from_nested(&nested.0))
    }
}

impl<'a> Index<usize> for Params<'a> {
    type Output = [u16];

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        bytemuck::cast_slice(&self.0[index])
    }
}


impl<'a> Display for Params<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, param) in self.iter().enumerate() {
            if i > 0 {
                f.write_str(";")?;
            }
            for (j, value) in param.iter().enumerate() {
                if j > 0 {
                    f.write_str(":")?;
                }
                if let Some(value) = value.get() {
                    write!(f, "{value}")?;
                }
            }
        }
        Ok(())
    }
}

impl<'a> Debug for Params<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter().map(|p| {
            fmt::from_fn(|f2| {
                f2.debug_list().entries(p.iter()).finish()
            })
        })).finish()
    }
}

#[derive(PartialEq, Eq, Deref, DerefMut)]
#[repr(transparent)]
struct Group([Param]);

const impl Group {
    pub fn new(values: &[Param]) -> &Self {
        unsafe { &*(values as *const [Param] as *const Self) }
    }

    pub fn as_values(&self) -> &[u16] {
        unsafe { &*(&self.0 as *const [Param] as *const [u16]) }
    }

    pub fn as_values_mut(&mut self) -> &mut [u16] {
        unsafe { &mut *(&mut self.0 as *mut [Param] as *mut [u16]) }
    }

    pub fn as_params(&self) -> &[Param] {
        &self.0
    }

    pub fn as_params_mut(&mut self) -> &mut [Param] {
        &mut self.0
    }
}

const impl<I> Index<I> for &mut Group where I: [const] SliceIndex<[u16]> {
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        self.as_values().index(index)
    }
}
const impl<I> IndexMut<I> for &mut Group where I: [const] SliceIndex<[u16]> {
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        self.as_values_mut().index_mut(index)
    }
}

const impl AsRef<[u16]> for &mut Group {
    #[inline]
    fn as_ref(&self) -> &[u16] {
        self.as_values()
    }
}
const impl AsMut<[u16]> for &mut Group {
    #[inline]
    fn as_mut(&mut self) -> &mut [u16] {
        self.as_values_mut()
    }
}

const impl Borrow<[u16]> for &mut Group {
    #[inline]
    fn borrow(&self) -> &[u16] {
        self.as_values()
    }
}

const impl BorrowMut<[u16]> for &mut Group {
    #[inline]
    fn borrow_mut(&mut self) -> &mut [u16] {
        self.as_values_mut()
    }
}
