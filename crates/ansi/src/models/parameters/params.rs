use crate::Escape;
use crate::parameters::parameters::Parameters;
use derive_more::{Deref, DerefMut, From, Into, IntoIterator};
use std::fmt;
use std::fmt::{Debug, Display};
use std::io::Write;
use std::ops::Index;
use utils::{Nested, NestedConstructor, NestedSlice};

#[derive(Clone, Copy, Default, PartialEq, Eq, Into, From, IntoIterator, Deref, DerefMut)]
pub struct Params<'a>(NestedSlice<'a, u16>);

impl<'a> Params<'a> {
    #[inline]
    #[must_use]
    pub fn empty() -> Self {
        Self(NestedSlice::new())
    }

    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self(NestedSlice::new())
    }

    #[inline]
    #[must_use]
    pub fn from_parameters<const N: usize>(parameters: &'a Parameters<N>) -> Self {
        Self(NestedSlice::from_nested(&parameters.0))
    }

    #[inline]
    #[must_use]
    pub fn from_raw_parts(values: &'a [u16], starts: &'a [usize]) -> Self {
        Self(NestedSlice::from_raw_parts(values, starts))
    }

    #[inline]
    #[must_use]
    pub fn to_parameters(self) -> Parameters {
        Parameters::from_params(self)
    }

    #[inline]
    #[must_use]
    pub fn to_owned(self) -> Parameters {
        Parameters::from_params(self)
    }
}
impl Index<usize> for Params<'_> {
    type Output = [u16];

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        bytemuck::cast_slice(&self.0[index])
    }
}

impl Display for Params<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, param) in self.iter().enumerate() {
            if i > 0 {
                f.write_str(";")?;
            }
            for (j, value) in param.iter().enumerate() {
                if j > 0 {
                    f.write_str(":")?;
                }
                write!(f, "{value}")?;
            }
        }
        Ok(())
    }
}

impl Debug for Params<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(
                self.iter()
                    .map(|p| fmt::from_fn(|f2| f2.debug_list().entries(p.iter()).finish())),
            )
            .finish()
    }
}

impl Escape for Params<'_> {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        for (i, param) in self.iter().enumerate() {
            if i > 0 {
                w.write_all(b";")?;
            }
            for (j, value) in param.iter().enumerate() {
                if j > 0 {
                    w.write_all(b":")?;
                }
                write!(w, "{value}")?;
            }
        }
        Ok(())
    }
}
