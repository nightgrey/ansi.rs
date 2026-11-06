use crate::from_str_parser;
use crate::{Escape, Param, Parameters, Params, ParametersError};
use crate::{Parameterized, ParameterizedMut};
use std::fmt;
use std::str::FromStr;
use utils::{Nested, NestedArray, NestedVariableMut};
use crate::parameters::from_str_manual;

/// ECMA-48 caps a control sequence at 32 parameters; the decoder sizes its
/// stack-allocated parameter storage to it.
pub const MAX_PARAMETERS: usize = 32;

/// Stack-allocated parameters of a CSI/DCS control sequence, sized for the
/// decoder's hot path.
///
/// Growth is fallible: overflow surfaces as an error instead of a panic
/// (excess parameters are the caller's call to drop). The read API lives on
/// [`Parameterized`]; growth on [`ParameterizedMut`].
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ParametersArray<const N: usize = MAX_PARAMETERS>(NestedArray<Param, N, N, u8>);

impl<const N: usize> ParametersArray<N> {
    /// Total value capacity of this storage. The default `N` is
    /// [`MAX_PARAMETERS`].
    pub const CAPACITY: usize = N;

    /// Creates stack-allocated parameter storage with capacity for `N`
    /// values (default [`MAX_PARAMETERS`]).
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self(NestedArray::new())
    }

    /// Consumes the array into owned [`Parameters`], copying the values and
    /// spilling to the heap if it overflows the inline capacity.
    #[inline]
    #[must_use]
    pub fn into_parameters<const A: usize>(self) -> Parameters<A> {
        Parameters::from_array(self)
    }
}

impl<const N: usize> Parameterized for ParametersArray<N> {
    type Inner = NestedArray<Param, N, N, u8>;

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
        Params::from_raw_parts(self.0.values(), self.0.starts())
    }
}

impl<const N: usize> ParameterizedMut for ParametersArray<N> {
    type InnerMut = NestedArray<Param, N, N, u8>;
    #[inline]
    fn inner_mut(&mut self) -> &mut Self::Inner {
        &mut self.0
    }

    fn capacity(&self) -> usize {
        self.0.capacity()
    }
}

/// Each value becomes its own main parameter; values past the capacity are
/// dropped.
impl<P: Into<Param>, const N: usize> FromIterator<P> for ParametersArray<N> {
    #[inline]
    fn from_iter<T: IntoIterator<Item = P>>(iter: T) -> Self {
        let mut params = Self::new();
        for value in iter {
            if params.try_push(value).is_err() {
                break;
            }
        }
        params
    }
}

impl<const N: usize> fmt::Display for ParametersArray<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.as_params(), f)
    }
}

impl<const N: usize> fmt::Debug for ParametersArray<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.as_params(), f)
    }
}

impl<const N: usize> Escape for ParametersArray<N> {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        self.as_params().escape(w)
    }
}

impl<const N: usize> FromStr for ParametersArray<N> {
    type Err = ParametersError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut params = Self::new();
        from_str_manual(s, &mut params)?;
        Ok(params)
    }
}
