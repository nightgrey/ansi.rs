use crate::{Escape, Param, ParametersArray, Params};
use crate::{Parameterized, ParameterizedMut};
use crate::{ParametersError};
use std::fmt;
use std::ops::{Index, IndexMut};
use std::slice::SliceIndex;
use std::str::FromStr;
use utils::{Nested, NestedFrom, NestedInfallibleMut, NestedIter, NestedVariableMut, NestedVec};
use crate::core::from_str_manual;

/// Owned, growable parameters of a CSI/DCS control sequence.
///
/// The read API lives on [`Parameterized`]; growth on [`ParameterizedMut`]
/// plus infallible inherent `push`/`extend` sugar.
#[derive(Clone, PartialEq, Eq)]
pub struct Parameters<const N: usize = 2>(pub(crate) NestedVec<Param, N, N, u8>);

impl<const N: usize> Parameters<N> {
    /// Inline capacity (in values) of this storage; longer parameter lists
    /// spill to the heap.
    pub const CAPACITY: usize = N;

    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self(NestedVec::new())
    }

    /// Creates parameter storage with capacity for `capacity` values.
    #[inline]
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self(NestedVec::with_capacity(capacity))
    }

    /// Build owned parameters from a stack-allocated [`ParametersArray`],
    /// copying its values.
    #[inline]
    #[must_use]
    pub fn from_array<const A: usize>(array: ParametersArray<A>) -> Self {
        let inner = array.into_inner();
        Self(NestedVec::from_raw_parts(inner.values(), inner.starts()))
    }

    /// Builds parameters from an iterator of main-parameter groups.
    #[inline]
    pub fn from_groups<U, G, I>(iter: I) -> Self
    where
        U: Into<Param>,
        G: IntoIterator<Item = U>,
        I: IntoIterator<Item = G>,
    {
        Self(NestedVec::from_groups(iter))
    }

    /// Appends a **new main parameter**.
    #[inline]
    pub fn push(&mut self, value: impl Into<Param>) {
        NestedInfallibleMut::push(&mut self.0, value.into());
    }

    /// Appends a **new main parameter** with the given subparameters.
    #[inline]
    pub fn push_group<U: Into<Param>>(&mut self, group: impl IntoIterator<Item = U>) {
        NestedInfallibleMut::push_group(&mut self.0, group);
    }

    /// Appends a **subparameter** to the last main parameter, creating it if
    /// the parameters are empty.
    #[inline]
    pub fn extend(&mut self, value: impl Into<Param>) {
        NestedInfallibleMut::extend(&mut self.0, value.into());
    }

    pub fn separate(&mut self) {
        NestedInfallibleMut::separate(&mut self.0)
    }

    /// Copy a borrowed [`Params`] view into owned parameters.
    #[inline]
    #[must_use]
    pub fn from_params(params: Params<'_>) -> Self {
        Self(NestedVec::from_nested(params.inner()))
    }

    /// Reconstruct parameters from the raw values and group-start offsets
    /// that back a [`ParametersArray`].
    pub fn from_raw_parts(values: &[Param], starts: &[u8]) -> Self {
        Self(NestedVec::from_raw_parts(values, starts))
    }
}

impl<const N: usize> Parameterized for Parameters<N> {
    type Inner = NestedVec<Param, N, N, u8>;
    #[inline]
    fn inner(&self) -> &Self::Inner {
        &self.0
    }

    #[inline]
    fn into_inner(self) -> Self::Inner {
        self.0
    }

    #[inline]
    fn as_params(&self) -> Params<'_> {
        Params::from_parameters(self)
    }
}

impl<const N: usize> ParameterizedMut for Parameters<N> {
    type InnerMut = NestedVec<Param, N, N, u8>;
    #[inline]
    fn inner_mut(&mut self) -> &mut Self::Inner {
        &mut self.0
    }

    fn capacity(&self) -> usize {
        self.0.capacity()
    }
}

impl Default for Parameters {
    #[inline]
    fn default() -> Self {
        Self(NestedVec::new())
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

impl<const N: usize> Escape for Parameters<N> {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        self.as_params().escape(w)
    }
}
impl<'a, const N: usize> IntoIterator for &'a Parameters<N> {
    type Item = &'a [Param];
    type IntoIter = NestedIter<'a, Param, u8>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<const N: usize, I: SliceIndex<[Param]>> Index<I> for Parameters<N> {
    type Output = I::Output;
    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        self.0.index(index)
    }
}
impl<const N: usize, I: SliceIndex<[Param]>> IndexMut<I> for Parameters<N> {
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        self.0.index_mut(index)
    }
}

impl<const N: usize> AsRef<[Param]> for Parameters<N> {
    fn as_ref(&self) -> &[Param] {
        self.0.as_ref()
    }
}

impl<'a, const N: usize> From<&'a Params<'a>> for Parameters<N> {
    #[inline]
    fn from(value: &'a Params<'a>) -> Self {
        Self::from_params(*value)
    }
}

impl<U: Into<Param>, const N: usize> FromIterator<U> for Parameters<N> {
    #[inline]
    fn from_iter<T: IntoIterator<Item = U>>(iter: T) -> Self {
        Self(NestedVec::from_iter(iter))
    }
}

impl<const N: usize> FromStr for Parameters<N> {
    type Err = ParametersError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut params =
            Self::with_capacity(s.bytes().filter(|&b| b == b';' || b == b':').count() + 1);
        from_str_manual(s, &mut params)?;
        Ok(params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mains_and_subs() {
        let p: Parameters = "1;2:3".parse().unwrap();
        let pa = p.as_params();
        assert_eq!(pa.count(), 2);
        assert_eq!(pa.get(0), Some(1));
        assert_eq!(pa.get(1), Some(2));
    }

    #[test]
    fn omitted_parameters_stay_omitted() {
        let p: Parameters = "1;;2".parse().unwrap();
        let pa = p.as_params();
        assert_eq!(pa.count(), 3);
        assert_eq!(pa.get(0), Some(1));
        assert_eq!(pa.get(1), None);
        assert_eq!(pa.get_or(1, 7), 7);
        assert_eq!(pa.get(2), Some(2));

        // Trailing separator: a trailing omitted parameter.
        let p: Parameters = "1;".parse().unwrap();
        assert_eq!(p.count(), 2);
        assert_eq!(p.main(1), None);

        // Explicit zero stays explicit.
        let p: Parameters = "1;0".parse().unwrap();
        assert_eq!(p.get(1), Some(0));
    }

    #[test]
    fn display_round_trips() {
        for s in ["", "1", "1;2", "1;;2", "1:2:3;4", "1;", ";5", "1:;2"] {
            let p: Parameters = s.parse().unwrap();
            assert_eq!(p.to_string(), s, "round-trip of {s:?}");
        }
    }

    #[test]
    fn empty_is_empty() {
        let p: Parameters = "".parse().unwrap();
        assert!(p.is_empty());
        assert_eq!(p.count(), 0);
    }
}
