use super::Params;
use crate::parser::State;
use derive_more::{From, Into, IntoIterator};
use std::fmt;
use std::ops::{Index, IndexMut};
use std::slice::SliceIndex;
use std::str::FromStr;
use thiserror::Error;
use utils::{
    Nested, NestedConstructor, NestedIndex, NestedIndexMut, NestedMut, NestedPush, NestedVec,
};
#[derive(Clone, Default, PartialEq, Eq, Into, From, IntoIterator)]
pub struct Parameters<const N: usize = 2>(pub(crate) NestedVec<u16, N, N>);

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
        P: Into<u16>,
    {
        Self(NestedVec::from_values(values.into_iter().map(Into::into)))
    }

    /// Build from grouped values, e.g. `Params::from_groups([&[38, 2, 255, 0, 0][..], &[1]])`.
    pub fn from_groups<'a, I, P>(groups: I) -> Self
    where
        I: IntoIterator<Item = &'a [P]>,
        P: Into<u16> + Copy + 'a,
    {
        Self(NestedVec::from_iter(
            groups
                .into_iter()
                .map(|g| g.iter().copied().map(Into::into)),
        ))
    }

    #[inline]
    pub fn from_params(params: Params<'_>) -> Self {
        Self(NestedVec::from_raw(params.as_inner(), params.as_indexes()))
    }

    #[inline]
    pub fn push(&mut self, values: impl IntoIterator<Item = u16>) {
        self.0.push(values);
    }

    #[inline]
    pub fn push_one(&mut self, value: u16) {
        self.0.push_one(value);
    }

    #[inline]
    pub fn extend(&mut self, values: impl IntoIterator<Item = u16>) {
        self.0.extend(values);
    }

    #[inline]
    pub fn extend_one(&mut self, value: u16) {
        self.0.extend_one(value);
    }

    #[inline]
    pub fn get<'a, I>(&'a self, index: I) -> Option<&'a I::Output>
    where
        I: SliceIndex<[u16]>,
        u16: 'a,
    {
        self.0.get_value(index)
    }

    #[inline]
    pub fn get_or<I: SliceIndex<[u16], Output = u16>>(&self, index: I, default: u16) -> u16 {
        self.0.get_value(index).copied().unwrap_or(default)
    }

    #[inline]
    pub fn get_or_default<I: SliceIndex<[u16], Output = u16>>(&self, index: I) -> u16 {
        self.0.get_value(index).copied().unwrap_or_default()
    }

    #[inline]
    pub fn get_group<'a, I: NestedIndex<'a, u16, Output = &'a [u16]>>(
        &'a self,
        index: I,
    ) -> Option<&'a [u16]> {
        self.0.get(index)
    }

    #[inline]
    pub fn get_group_mut<'a, I: NestedIndexMut<'a, u16, Output = &'a mut [u16]>>(
        &'a mut self,
        index: I,
    ) -> Option<&'a mut [u16]> {
        self.0.get_mut(index)
    }

    #[inline]
    pub fn as_slice(&self) -> &[u16] {
        self.0.as_inner()
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [u16] {
        self.0.as_inner_mut()
    }

    #[inline]
    pub fn as_params(&self) -> Params<'_> {
        Params::from_parameters(self)
    }

    #[inline]
    pub fn to_vec(self) -> Vec<u16> {
        self.0.as_inner().to_vec()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }
    
    #[inline]
    pub fn capacity(&self) -> usize {
        self.0.capacity()
    }
}

impl<const N: usize> Index<usize> for Parameters<N> {
    type Output = u16;

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        unsafe { std::mem::transmute(&self.as_slice()[index]) }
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
        fmt::Display::fmt(&self.as_params(), f)
    }
}

impl<const N: usize> fmt::Debug for Parameters<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.as_params(), f)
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
        let mut params = Self::with_capacity(
            1 + s
                .as_bytes()
                .iter()
                .filter(|&&byte| byte == b';' || byte == b':')
                .count(),
        );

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
                        None if in_group => params.extend_one(0),
                        // Empty main (`;`, `1;;`) opens a fresh `[0]` group, so it
                        // is a *Main*, not a Sub.
                        None => params.push_one(0u16),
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
