//! The parameter API, written once.
//!
//! [`Parameterized`] provides the entire read surface over anything that
//! stores [`Param`]s in a nested layout ([`Params`], [`Parameters`],
//! [`ParametersArray`](crate::ParametersArray)); [`ParameterizedMut`] adds
//! mutation and growth for the owned types. Implementors only supply
//! `inner()`/`inner_mut()`, so the API cannot drift between the storage
//! variants.
//!
//! # Two tiers, two indexing levels
//!
//! The **standard tier** deals in *values* (`u16` / `Option<u16>`, `None` =
//! omitted); the **param tier** deals in the raw [`Param`] storage
//! (references and slices):
//!
//! | level | standard (values) | param (storage) |
//! |---|---|---|
//! | flat | [`get`](Parameterized::get), [`get_or`](Parameterized::get_or), [`iter`](Parameterized::iter), [`iter_or`](Parameterized::iter_or), [`len`](Parameterized::len) | [`param`](Parameterized::param), [`param_or`](Parameterized::param_or), [`param_mut`](ParameterizedMut::param_mut) |
//! | group | [`main`](Parameterized::main), [`main_or`](Parameterized::main_or), [`sub`](Parameterized::sub), [`sub_or`](Parameterized::sub_or), [`has_subs`](Parameterized::has_subs), [`group`](Parameterized::group), [`group_or`](Parameterized::group_or), [`groups`](Parameterized::groups), [`groups_or`](Parameterized::groups_or), [`count`](Parameterized::count) | [`param_group`](Parameterized::param_group), [`param_group_or`](Parameterized::param_group_or), [`param_groups`](Parameterized::param_groups), [`param_group_mut`](ParameterizedMut::param_group_mut), [`param_groups_mut`](ParameterizedMut::param_groups_mut) |

use crate::{Param, Parameters, ParametersError, Params};
use std::fmt::Debug;
use utils::{
    Nested, NestedFixedMut, NestedInfallibleMut, NestedIter, NestedIterMut, NestedVariableMut,
};

/// Read access to the ANSI parameters carried by a sequence, in their
/// nested (main-`:`-sub) layout.
pub trait Parameterized: Debug {
    type Inner: Nested<Param, u8>;

    /// The underlying nested storage.
    fn inner(&self) -> &Self::Inner;

    /// Consumes the parameters, returning the underlying nested storage.
    fn into_inner(self) -> Self::Inner
    where
        Self: Sized;

    /// The borrowed view over these parameters.
    fn as_params(&self) -> Params<'_>;

    /// Clones these parameters into owned [`Parameters`] storage.
    #[inline]
    fn to_parameters<const N: usize>(&self) -> Parameters<N> {
        Parameters::from_params(self.as_params())
    }

    // ── standard tier, flat ───────────────────────────────────────────

    /// The value at flat index `i`: `None` when out of range *or* omitted.
    #[inline]
    fn get(&self, i: usize) -> Option<u16> {
        self.inner().get(i).and_then(|p| p.get())
    }

    /// The value at flat index `i`, or `default` when out of range or
    /// omitted.
    #[inline]
    fn get_or(&self, i: usize, default: u16) -> u16 {
        self.get(i).unwrap_or(default)
    }

    /// Iterates over all values flat, ignoring group boundaries (`None` =
    /// omitted).
    #[inline]
    fn iter(&self) -> impl Iterator<Item = Option<u16>> + '_ {
        self.inner().iter().map(|p| p.get())
    }

    /// Iterates over all values flat, substituting `default` for omitted
    /// parameters — the explicit-copy path for consumers that need plain
    /// `u16`s.
    #[inline]
    fn iter_or(&self, default: u16) -> impl Iterator<Item = u16> + '_ {
        self.inner().iter().map(move |p| p.get_or(default))
    }

    /// Total number of parameters, counted flat (subparameters included).
    #[inline]
    fn len(&self) -> usize {
        self.inner().len()
    }

    /// `true` if there are no parameters at all.
    #[inline]
    fn is_empty(&self) -> bool {
        self.inner().is_empty()
    }

    // ── standard tier, groups ─────────────────────────────────────────

    /// Number of `;`-separated main parameters.
    #[inline]
    fn count(&self) -> usize {
        self.inner().count()
    }

    /// Main parameter `i` (the value before any `:`): `None` when out of
    /// range *or* omitted.
    #[inline]
    fn main(&self, i: usize) -> Option<u16> {
        self.param_group(i)?.first().and_then(|p| p.get())
    }

    /// Main parameter `i`, or `default` when out of range or omitted.
    #[inline]
    fn main_or(&self, i: usize, default: u16) -> u16 {
        self.main(i).unwrap_or(default)
    }

    /// Subparameter `j` of main parameter `i`: `None` when out of range
    /// *or* omitted. `j` indexes the whole group, so `sub(i, 0) == main(i)`.
    #[inline]
    fn sub(&self, i: usize, j: usize) -> Option<u16> {
        self.param_group(i)?.get(j).and_then(|p| p.get())
    }

    /// Subparameter `j` of main parameter `i`, or `default` when out of
    /// range or omitted.
    #[inline]
    fn sub_or(&self, i: usize, j: usize, default: u16) -> u16 {
        self.sub(i, j).unwrap_or(default)
    }

    /// Whether main parameter `i` carries `:`-subparameters.
    #[inline]
    fn has_subs(&self, i: usize) -> bool {
        self.param_group(i).is_some_and(|g| g.len() > 1)
    }

    /// The values of main parameter `i` and its subparameters (`None` =
    /// omitted), or `None` when `i` is out of range.
    #[inline]
    fn group(&self, i: usize) -> Option<impl Iterator<Item = Option<u16>> + '_> {
        Some(self.param_group(i)?.iter().map(|p| p.get()))
    }

    /// Like [`group`](Self::group), but yields `default`'s values when `i`
    /// is out of range.
    #[inline]
    fn group_or<'a>(
        &'a self,
        i: usize,
        default: &'a [Param],
    ) -> impl Iterator<Item = Option<u16>> + 'a {
        self.param_group_or(i, default).iter().map(|p| p.get())
    }

    /// Iterates over the main parameters, each as an iterator of its values
    /// (`None` = omitted).
    #[inline]
    fn groups(&self) -> impl Iterator<Item = impl Iterator<Item = Option<u16>> + '_> + '_ {
        self.param_groups().map(|g| g.iter().map(|p| p.get()))
    }

    /// Iterates over the main parameters, each as an iterator of its values
    /// with `default` substituted for omitted parameters.
    #[inline]
    fn groups_or(&self, default: u16) -> impl Iterator<Item = impl Iterator<Item = u16> + '_> + '_ {
        self.param_groups()
            .map(move |g| g.iter().map(move |p| p.get_or(default)))
    }

    // ── param tier (storage references) ───────────────────────────────

    /// The raw [`Param`] at flat index `i`.
    #[inline]
    fn param(&self, i: usize) -> Option<&Param> {
        self.inner().get(i)
    }

    /// The raw [`Param`] at flat index `i`, or `default` when out of range.
    #[inline]
    fn param_or<'a>(&'a self, i: usize, default: &'a Param) -> &'a Param {
        self.param(i).unwrap_or(default)
    }

    /// Main parameter `i` with its subparameters, as a raw slice.
    #[inline]
    fn param_group(&self, i: usize) -> Option<&[Param]> {
        let starts = self.inner().starts();
        if i + 1 >= starts.len() {
            return None;
        }
        self.inner()
            .values()
            .get(usize::from(starts[i])..usize::from(starts[i + 1]))
    }

    /// Like [`param_group`](Self::param_group), but returns `default` when
    /// `i` is out of range.
    #[inline]
    fn param_group_or<'a>(&'a self, i: usize, default: &'a [Param]) -> &'a [Param] {
        self.param_group(i).unwrap_or(default)
    }

    /// Iterates over the main parameters as raw slices.
    #[inline]
    fn param_groups(&self) -> NestedIter<'_, Param, u8> {
        self.inner().groups()
    }
}

/// [`Parameterized`] plus mutation and growth, for the owned storage types.
pub trait ParameterizedMut: Parameterized {
    type InnerMut: NestedVariableMut<Param, u8>;

    /// The underlying nested storage, mutably.
    fn inner_mut(&mut self) -> &mut Self::InnerMut;

    // ── growth ────────────────────────────────────────────────────────

    /// Appends a **new main parameter**.
    #[inline]
    fn try_push<U: Into<Param>>(
        &mut self,
        val: U,
    ) -> Result<(), <Self::InnerMut as NestedVariableMut<Param, u8>>::Error> {
        self.inner_mut().try_push(val)
    }

    /// Appends a **new main parameter** with the given subparameters.
    #[inline]
    fn try_push_group<U: Into<Param>>(
        &mut self,
        items: impl IntoIterator<Item = U>,
    ) -> Result<(), <Self::InnerMut as NestedVariableMut<Param, u8>>::Error> {
        self.inner_mut().try_push_group(items)
    }

    /// Appends a **subparameter** to the last main parameter, creating it if
    /// the parameters are empty.
    #[inline]
    fn try_extend<U: Into<Param>>(
        &mut self,
        val: U,
    ) -> Result<(), <Self::InnerMut as NestedVariableMut<Param, u8>>::Error> {
        self.inner_mut().try_extend(val)
    }

    /// Appends **subparameters** to the last main parameter, creating it if
    /// the parameters are empty.
    #[inline]
    fn try_extend_group<U: Into<Param>>(
        &mut self,
        items: impl IntoIterator<Item = U>,
    ) -> Result<(), <Self::InnerMut as NestedVariableMut<Param, u8>>::Error> {
        self.inner_mut().try_extend_group(items)
    }

    fn try_separate(
        &mut self,
    ) -> Result<(), <Self::InnerMut as NestedVariableMut<Param, u8>>::Error> {
        self.inner_mut().try_separate()
    }

    /// Keeps only the first `len` parameters (flat), removing the rest.
    #[inline]
    fn truncate(&mut self, len: usize) {
        self.inner_mut().truncate(len);
    }

    /// Removes all parameters.
    #[inline]
    fn clear(&mut self) {
        self.inner_mut().clear();
    }

    /// Total value capacity of the underlying storage.
    fn capacity(&self) -> usize;

    /// Removes the last parameter (flat). Returns `true` if one was removed.
    #[inline]
    fn pop(&mut self) -> bool {
        self.inner_mut().pop()
    }

    /// Builds parameter storage from an iterator of main-parameter groups.
    fn try_from_groups<U, G, I>(
        iter: I,
    ) -> Result<Self, <Self::InnerMut as NestedVariableMut<Param, u8>>::Error>
    where
        Self: Sized + Default,
        U: Into<Param>,
        G: IntoIterator<Item = U>,
        I: IntoIterator<Item = G>,
    {
        let mut params = Self::default();
        for group in iter {
            params.try_push_group(group)?;
        }
        Ok(params)
    }

    // ── param tier (storage references) ───────────────────────────────

    /// The raw [`Param`] at flat index `i`, mutably.
    #[inline]
    fn param_mut(&mut self, i: usize) -> Option<&mut Param> {
        self.inner_mut().get_mut(i)
    }

    /// Main parameter `i` with its subparameters, as a mutable raw slice.
    #[inline]
    fn param_group_mut(&mut self, i: usize) -> Option<&mut [Param]> {
        self.inner_mut().group_mut(i)
    }

    /// Iterates over the main parameters as mutable raw slices.
    #[inline]
    fn param_groups_mut(&mut self) -> NestedIterMut<'_, Param, u8> {
        self.inner_mut().groups_mut()
    }
}

impl<P: Parameterized> Parameterized for &P {
    type Inner = P::Inner;

    fn inner(&self) -> &Self::Inner {
        P::inner(self)
    }

    fn into_inner(self) -> Self::Inner
    where
        Self: Sized,
    {
        panic!("")
    }

    fn as_params(&self) -> Params<'_> {
        P::as_params(self)
    }
}

impl<P: Parameterized> Parameterized for &mut P {
    type Inner = P::Inner;

    fn inner(&self) -> &Self::Inner {
        P::inner(self)
    }

    fn into_inner(self) -> Self::Inner
    where
        Self: Sized,
    {
        todo!()
    }

    fn as_params(&self) -> Params<'_> {
        P::as_params(self)
    }
}
impl<P: ParameterizedMut> ParameterizedMut for &mut P {
    type InnerMut = P::InnerMut;

    fn inner_mut(&mut self) -> &mut Self::InnerMut {
        P::inner_mut(self)
    }

    fn capacity(&self) -> usize {
        P::capacity(self)
    }
}
