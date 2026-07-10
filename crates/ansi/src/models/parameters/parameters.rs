use std::fmt;
use std::fmt::{Debug, Display};
use std::ops::{Index, IndexMut};
use std::slice::SliceIndex;
use std::str::FromStr;
use derive_more::{From, Into, IntoIterator};
use thiserror::Error;
use utils::{Nested, NestedConstructor, NestedPush, NestedIndex, NestedIndexMut, NestedMut, NestedVec};
use crate::parameters::param::Param;
use crate::models::parameters::params::Params;
use crate::parser::State;

/// Owned CSR container: `38:2:255:0:0;1` becomes
///
///   values:  [38, 2, 255, 0, 0, 1]
///   offsets: [0, 5, 6]
///
/// Group i = values[offsets[i] as usize .. offsets[i+1] as usize].
#[derive(Clone, Default, PartialEq, Eq, Into, From, IntoIterator)]
pub struct Parameters<const N: usize = 2>(pub(crate) NestedVec<Param, N, N>);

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