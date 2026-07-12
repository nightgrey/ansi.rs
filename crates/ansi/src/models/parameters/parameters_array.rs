use std::fmt;
use std::ops::{Index, IndexMut};
use std::slice::SliceIndex;
use std::str::FromStr;
use thiserror::Error;
use utils::{Nested, NestedArray, NestedConstructor, NestedIndex, NestedIndexMut, NestedPush, NestedError, TryNestedMut, NestedMut};
use crate::{Params};
use crate::parser::{InlineParser, State};
use derive_more::{AsMut, AsRef, From, Into, IntoIterator};

#[derive(Clone, Default, Into, From, IntoIterator, AsRef, AsMut)]
#[as_ref(forward)]
#[as_mut(forward)]
pub struct ParametersArray<const N: usize = 2>(NestedArray<u16, N, N>);

impl<const N: usize> ParametersArray<N> {
    #[inline]
    #[must_use]
    pub fn empty() -> Self {
        Self(NestedArray::new())
    }

    #[inline]
    pub fn new<I>(intermediates: impl IntoIterator<Item = I>) -> Self
    where
        Self: FromIterator<I>,
    {
        Self::from_iter(intermediates)
    }


    #[inline]
    pub fn from_groups<Group: IntoIterator<Item = u16>, I: IntoIterator<Item = Group>>(
        iter: I,
    ) -> Self {
        Self(NestedArray::from_groups(iter))
    }

    #[inline]
    #[must_use]
    pub fn from_params(params: Params<'_>) -> Self {
        Self(NestedArray::from_raw_parts(
            params.as_inner(),
            params.as_indexes(),
        ))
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
    pub fn try_push(&mut self, values: impl IntoIterator<Item = u16>) -> Result<(),     NestedError> {
        self.0.try_push(values)
    }

    #[inline]
    pub fn try_push_one(&mut self, value: u16) -> Result<(), NestedError> {
        self.0.try_push_one(value)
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
    pub fn try_extend(&mut self, values: impl IntoIterator<Item = u16>) -> Result<(), NestedError> {
        self.0.try_extend(values)
    }

    #[inline]
    pub fn try_extend_one(&mut self, value: u16) -> Result<(), NestedError> {
        self.0.try_extend_one(value)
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
    #[must_use]
    pub fn as_slice(&self) -> &[u16] {
        self.0.as_inner()
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [u16] {
        self.0.as_inner_mut()
    }

    #[inline]
    #[must_use]
    pub fn as_ref(&self) -> Params<'_> {
        dbg!(self.as_inner(), self.as_indexes());
        Params::from_raw_parts(self.as_inner(), self.as_indexes())
    }

    #[inline]
    #[must_use]
    pub fn as_params(&self) -> Params<'_> {
        self.as_ref()
    }

    #[inline]
    #[must_use]
    pub fn to_vec(self) -> Vec<u16> {
        self.0.as_inner().to_vec()
    }

    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[inline]
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.0.capacity()
    }
}

impl<const N: usize> Index<usize> for ParametersArray<N> {
    type Output = u16;

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        unsafe { std::mem::transmute(&self.as_slice()[index]) }
    }
}

impl<const N: usize> IndexMut<usize> for ParametersArray<N> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        bytemuck::cast_mut(&mut self.as_mut_slice()[index])
    }
}

impl<const N: usize> fmt::Display for ParametersArray<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_ref(), f)
    }
}

impl<const N: usize> fmt::Debug for ParametersArray<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.as_ref(), f)
    }
}

/// Error returned by [`ParametersArray::from_str`]
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ParseParamsError {
    #[error("invalid byte at index {0}")]
    InvalidByte(usize),
    #[error("parameter value overflow at index {0}")]
    Overflow(usize),
}

impl<const N: usize> FromStr for ParametersArray<N> {
    type Err = crate::ParseParametersError;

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
            return Ok(Self::empty());
        }
        let bytes = s.as_bytes();

        let mut params = Self::empty();
        let mut current: Option<u16> = None;
        let mut in_group = false;

        InlineParser::new(bytes)
            .with(State::CsiParam)
            .try_for_each(|transition| {
                let byte = transition.byte();
                if transition.state != State::CsiParam {
                    return Err(crate::ParseParametersError::Invalid);
                }

                match byte {
                    b'0'..=b'9' => {
                        let digit = u16::from(byte - b'0');
                        match current
                            .unwrap_or(0)
                            .checked_mul(10)
                            .and_then(|x| x.checked_add(digit))
                        {
                            Some(next) => current = Some(next),
                            None => return Err(crate::ParseParametersError::Overflow),
                        }
                    }
                    b':' => {
                        let value = current.take().unwrap_or(0);

                        if in_group  {
                            params.try_extend_one(value)?;
                        } else {
                            params.try_push_one(value)?;
                        }

                        in_group = true;
                    }
                    b';' => {
                        match current.take() {
                            Some(value) => {
                                if in_group  {
                                    params.try_extend_one(value)?;
                                } else {
                                    params.try_push_one(value )?;
                                }
                            }
                            // Trailing empty sub (`1:;`) defaults to 0 within the group.
                            None if in_group => params.try_extend_one(0)?,
                            // Empty main (`;`, `1;;`) opens a fresh `[0]` group, so it
                            // is a *Main*, not a Sub.
                            None => params.try_push_one(0u16)?,
                        }
                        in_group = false;
                    }
                    _ => {}
                }
                Ok(())
            })?;

        if let Some(value) = current {
            if in_group  {
                params.try_extend_one(value )?;
            } else {
                params.try_push_one(value )?;
            }
        }

        Ok(params)
    }
}
impl<const N: usize> Nested<u16> for ParametersArray<N> {
    fn as_inner(&self) -> &[u16] {
        self.0.as_inner()
    }

    fn as_indexes(&self) -> &[usize] {
        self.0.as_indexes()
    }
}

impl<const N: usize> FromIterator<u16> for ParametersArray<N> {
    #[inline]
    fn from_iter<T>(iter: T) -> Self
    where
        T: IntoIterator<Item = u16>,
    {
        Self(NestedArray::from_iter(iter))
    }
}

impl<'a, const N: usize> FromIterator<&'a u16> for ParametersArray<N> {
    #[inline]
    fn from_iter<T>(iter: T) -> Self
    where
        T: IntoIterator<Item = &'a u16>,
    {
        Self(NestedArray::from_iter(iter.into_iter().copied()))
    }
}

impl<const N: usize, I> Extend<I> for ParametersArray<N>
where
    NestedArray<u16, N, N>: Extend<I>,
{
    fn extend<T: IntoIterator<Item = I>>(&mut self, iter: T) {
        Extend::extend(&mut self.0, iter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qwe() {
        dbg!(ParametersArray::<2>::from_str("1:2:3:4"));
    }
}
