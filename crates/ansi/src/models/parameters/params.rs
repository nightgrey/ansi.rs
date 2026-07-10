use std::fmt;
use std::fmt::{Debug, Display};
use std::ops::Index;
use derive_more::{Deref, DerefMut, From, Into, IntoIterator};
use utils::{Nested, NestedSlice};
use crate::parameters::param::Param;
use crate::parameters::parameters::Parameters;

#[derive(Clone, Default, PartialEq, Eq, Into, From, IntoIterator, Deref, DerefMut)]
pub struct Params<'a>(NestedSlice<'a, Param>);

impl<'a> Params<'a> {
    #[inline]
    pub fn from_parameters<const N: usize>(parameters: &'a Parameters<N>) -> Self {
        Self(NestedSlice::from_nested(&parameters.0))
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