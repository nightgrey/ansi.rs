use crate::{Escape, Param, Parameters, Params, ParseParametersError};
use std::fmt;
use std::str::FromStr;
use utils::{Nested, NestedArray};
use crate::parameters::from_str;
use crate::parameterized::{NestedParameters, NestedParametersMut};

/// ECMA-48 caps a control sequence at 32 parameters; the decoder sizes its
/// stack-allocated parameter storage to it.
pub const MAX_PARAMETERS: usize = 32;

/// Stack-allocated parameters of a CSI/DCS control sequence, sized for the
/// decoder's hot path.
///
/// Growth is fallible: overflow surfaces as an error instead of a panic
/// (excess parameters are the caller's call to drop). The read API lives on
/// [`NestedParameters`]; growth on [`NestedParametersMut`].
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ParametersArray<const N: usize = MAX_PARAMETERS>(NestedArray<Param, N, N, u8>);

impl<const N: usize> ParametersArray<N> {
    /// Total value capacity of this storage. The default `N` is
    /// [`MAX_PARAMETERS`].
    pub const CAPACITY: usize = N;

    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self(NestedArray::new())
    }

    /// Clones owned [`Parameters`] into stack storage, truncating groups
    /// that don't fit.
    #[inline]
    #[must_use]
    pub fn from_parameters<const M: usize>(params: &Parameters<M>) -> Self {
        let mut array = Self::new();
        for group in params.param_groups() {
            if array.try_push_group(group.iter().copied()).is_err() {
                break;
            }
        }
        array
    }
}

impl<const N: usize> NestedParameters for ParametersArray<N> {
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

impl<const N: usize> NestedParametersMut for ParametersArray<N> {
    #[inline]
    fn inner_mut(&mut self) -> &mut Self::Inner {
        &mut self.0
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
    type Err = ParseParametersError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut params = Self::new();
        from_str(s, &mut params.0)?;
        Ok(params)
    }
}
