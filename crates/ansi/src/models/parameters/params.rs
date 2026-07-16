use crate::{Escape, Param, Parameters};
use std::fmt;
use std::fmt::{Debug, Display};
use std::io::Write;
use std::ops::Index;
use std::slice::SliceIndex;
use utils::{NestedFrom, NestedIter, NestedSlice};
use crate::parameterized::NestedParameters;

/// A borrowed view over the parameters of a CSI/DCS control sequence.
///
/// Parameters are `;`-separated *main parameters*, each optionally carrying
/// `:`-separated *subparameters* — a jagged structure stored flat. Elements
/// are [`Param`]s, so a parameter that was *present but omitted* (`CSI ; 5 ~`)
/// stays distinguishable from one that is out of range, and from an explicit
/// `0` (`CSI 0 ; 5 ~`). ANSI needs the distinction: defaults are
/// per-sequence (`0` for ED, `1` for CUU, `-1` for mode reports, …).
///
/// This is the *entire* parameter API: the owned storage types
/// ([`Parameters`], [`ParametersArray`](crate::ParametersArray)) hand out a
/// `Params` via `as_params()` and forward to it.
///
/// # Indexing levels
///
/// Like the rest of the crate, standard slice names are element-level over
/// the flat parameter buffer, and group access is spelled out:
///
/// - **Flat**: [`get`](Self::get), [`get_or`](Self::get_or),
///   [`iter`](Self::iter), [`iter_or`](Self::iter_or), [`len`](Self::len),
///   [`is_empty`](Self::is_empty), `Index<usize>`.
/// - **Main parameters (groups)**: [`param`](Self::param),
///   [`param_or`](Self::param_or), [`sub`](Self::sub),
///   [`sub_or`](Self::sub_or), [`has_subs`](Self::has_subs),
///   [`group`](Self::group), [`groups`](Self::groups),
///   [`count`](Self::count).
///
/// There is deliberately no zero-cost `&[u16]` view: [`Param`] is
/// offset-encoded (`n + 1` in a `NonZeroU16`), so bytewise reinterpretation
/// is wrong by construction. Where a contiguous run of `u16`s is genuinely
/// required, [`iter_or`](Self::iter_or) pays the copy explicitly.
#[derive(Copy)]
#[derive_const(Clone)]
pub struct Params<'a>(pub(super) NestedSlice<'a, Param, u8>);

impl<'a> Params<'a> {
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self(NestedSlice::default())
    }

    /// Creates a view over raw parts (see [`utils::NestedFrom`] for the
    /// invariant the parts must uphold).
    #[inline]
    #[must_use]
    pub fn from_parameters<const N: usize>(params: &'a Parameters<N>) -> Self {
        Self(NestedSlice::from_nested(&params.0))
    }
    
    /// Creates a view over raw parts (see [`utils::NestedFrom`] for the
    /// invariant the parts must uphold).
    #[inline]
    #[must_use]
    pub fn from_raw_parts(values: &'a [Param], starts: &'a [u8]) -> Self {
        Self(NestedSlice::from_raw_parts(values, starts))
    }
}


impl<'a> NestedParameters for Params<'a> {
    type Inner = NestedSlice<'a, Param, u8>;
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
        *self
    }
}


impl Default for Params<'_> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Display for Params<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, group) in self.param_groups().enumerate() {
            if i > 0 {
                f.write_str(";")?;
            }
            for (j, value) in group.iter().enumerate() {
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
                self.param_groups()
                    .map(|g| fmt::from_fn(|f2| f2.debug_list().entries(g.iter()).finish())),
            )
            .finish()
    }
}

impl Escape for Params<'_> {
    fn escape(&self, w: &mut dyn Write) -> std::io::Result<()> {
        for (i, group) in self.param_groups().enumerate() {
            if i > 0 {
                w.write_all(b";")?;
            }
            for (j, value) in group.iter().enumerate() {
                if j > 0 {
                    w.write_all(b":")?;
                }
                write!(w, "{value}")?;
            }
        }
        Ok(())
    }
}

impl<'a> IntoIterator for Params<'a> {
    type Item = &'a [Param];
    type IntoIter = NestedIter<'a, Param, u8>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
       self.0.into_iter()
    }
}

impl<'b> IntoIterator for &'b Params<'_> {
    type Item = &'b [Param];
    type IntoIter = NestedIter<'b, Param, u8>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<I: SliceIndex<[Param]>> Index<I> for Params<'_> {
    type Output = I::Output;
    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        self.0.index(index)
    }
}

impl AsRef<[Param]> for Params<'_> {
    fn as_ref(&self) -> &[Param] {
        self.0.as_ref()
    }
}

impl<'a> From<&'a Parameters> for Params<'a> {
    #[inline]
    fn from(nested: &'a Parameters) -> Self {
        Self(NestedSlice::from_nested(&nested.0))
    }
}

impl<'b> PartialEq<Params<'b>> for Params<'_> {
    fn eq(&self, other: &Params<'b>) -> bool {
        self.0.eq(&other.0)
    }
}

impl Eq for Params<'_> {}
