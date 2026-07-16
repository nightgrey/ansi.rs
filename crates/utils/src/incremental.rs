use core::fmt;
use std::hint;
use std::iter::{FusedIterator, TrustedLen};
use std::marker::Destruct;
use std::ops::{Deref, DerefMut};

/// `Incremental` is a type that represents either success ([`Ok(T)`]) or advancement ([`Advance`]). Both carry the amount of incremental progress [`U`].
///
/// # Examples
///
/// ````
/// use utils::Incremental;
///
/// struct Value;
///
/// let ok = Incremental::Ok(Value, 10);
/// let advance = Incremental::Advance(10);
///
/// assert_eq!(ok.progress(), advance.progress());
///
#[derive(Copy, Debug, Hash)]
#[derive_const(PartialEq, PartialOrd, Eq, Ord)]
pub enum Incremental<T, U = usize> {
    /// Contains the value and progress.
    Ok(T, U),

    /// Represents advancement nd contains the progress.
    Advance(U),
}
impl<T, U> Clone for Incremental<T, U>
where
    T: Clone,
    U: Clone,
{
    #[inline]
    fn clone(&self) -> Self {
        match self {
            Ok(x, unit) => Ok(x.clone(), unit.clone()),
            Advance(x) => Advance(x.clone()),
        }
    }

    #[inline]
    fn clone_from(&mut self, source: &Self) {
        match (self, source) {
            (Ok(to, to_unit), Ok(from, from_unit)) => {
                to.clone_from(from);
                to_unit.clone_from(from_unit);
            }
            (Advance(to), Advance(from)) => to.clone_from(from),
            (to, from) => *to = from.clone(),
        }
    }
}
use Incremental::*;
use number::Number;

impl<T, U> Incremental<T, U> {
    // ------- introspection -------
    #[must_use = "if you intended to assert that this is ok, consider `.unwrap()` instead"]
    #[inline]
    pub const fn is_ok(&self) -> bool {
        matches!(self, Ok(_, _))
    }

    #[must_use]
    #[inline]
    pub const fn is_ok_and<F>(self, f: F) -> bool
    where
        F: [const] FnOnce(T) -> bool + [const] Destruct,
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(x, _) => f(x),
            _ => false,
        }
    }

    #[must_use = "if you intended to assert that this is partial, consider `.unwrap_advance()` instead"]
    #[inline]
    pub const fn is_advance(&self) -> bool {
        matches!(self, Advance(_))
    }

    #[must_use]
    #[inline]
    pub const fn is_advance_and<F>(self, f: F) -> bool
    where
        F: [const] FnOnce(U) -> bool + [const] Destruct,
        U: [const] Destruct,
        T: [const] Destruct,
    {
        match self {
            Advance(u) => f(u),
            _ => false,
        }
    }

    #[inline]
    pub const fn ok(self) -> Option<T>
    where
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(x, _) => Some(x),
            _ => Option::None,
        }
    }

    /// Returns the advance amount.
    #[inline]
    pub const fn advance(self) -> Option<U>
    where
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Advance(u) => Some(u),
            Ok(_, _) => None,
        }
    }

    /// Returns the progress.
    #[inline]
    pub const fn progress(&self) -> U
    where
        T: [const] Destruct,
        U: [const] Destruct + Copy,
    {
        match self {
            Advance(u) => *u,
            Ok(_, u) => *u,
        }
    }

    // ------- reference adapters -------
    #[inline]
    pub const fn as_ref(&self) -> Incremental<&T, &U> {
        match self {
            Ok(x, u) => Ok(x, u),
            Advance(u) => Advance(u),
        }
    }

    #[inline]
    pub const fn as_mut(&mut self) -> Incremental<&mut T, &mut U> {
        match self {
            Ok(x, u) => Ok(x, u),
            Advance(u) => Advance(u),
        }
    }

    // ------- transforming contained values -------
    /// Only transforms `Ok`; passes `Partial` / `None` through.
    #[inline]
    pub const fn map<V, F>(self, op: F) -> Incremental<V, U>
    where
        F: [const] FnOnce(T) -> V + [const] Destruct,
        U: [const] Destruct,
        T: [const] Destruct,
    {
        match self {
            Ok(t, u) => Ok(op(t), u),
            Advance(u) => Advance(u),
        }
    }

    #[inline]
    #[must_use = "if you don't need the returned value, use `if let` instead"]
    pub const fn map_or<V, F>(self, default: V, f: F) -> V
    where
        F: [const] FnOnce(T) -> V + [const] Destruct,
        T: [const] Destruct,
        U: [const] Destruct,
        V: [const] Destruct,
    {
        match self {
            Ok(t, _) => f(t),
            _ => default,
        }
    }

    #[inline]
    pub const fn map_or_else<V, D, F>(self, default: D, f: F) -> V
    where
        D: [const] FnOnce() -> V + [const] Destruct, // no error value for `None`
        F: [const] FnOnce(T) -> V + [const] Destruct,
        Self: [const] Destruct,
    {
        match self {
            Ok(t, _) => f(t),
            _ => default(),
        }
    }

    #[inline]
    pub const fn map_or_default<V, F>(self, f: F) -> V
    where
        F: [const] FnOnce(T) -> V + [const] Destruct,
        V: [const] Default,
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(t, _) => f(t),
            _ => V::default(),
        }
    }

    /// Transforms the progress value.
    #[inline]
    pub const fn map_progress<V, O>(self, op: O) -> Incremental<T, V>
    where
        O: [const] FnOnce(U) -> V + [const] Destruct,
        Self: [const] Destruct,
    {
        match self {
            Ok(t, u) => Ok(t, op(u)),
            Advance(u) => Advance(op(u)),
        }
    }

    #[inline]
    pub const fn inspect<F>(self, f: F) -> Self
    where
        F: [const] FnOnce(&T) + [const] Destruct,
    {
        if let Ok(ref t, _) = self {
            f(t);
        }
        self
    }

    #[inline]
    pub const fn inspect_advance<F>(self, f: F) -> Self
    where
        F: [const] FnOnce(&U) + [const] Destruct,
    {
        if let Advance(ref u) = self {
            f(u);
        }
        self
    }

    // ------- deref adapters (for references) -------
    #[inline]
    pub const fn as_deref(&self) -> Incremental<&T::Target, &U>
    where
        T: [const] Deref,
    {
        self.as_ref().map(Deref::deref)
    }

    #[inline]
    pub const fn as_deref_mut(&mut self) -> Incremental<&mut T::Target, &mut U>
    where
        T: [const] DerefMut,
    {
        self.as_mut().map(DerefMut::deref_mut)
    }

    // ------- iterator constructors (only for `Ok`) -------
    #[inline]
    pub const fn iter(&self) -> Iter<'_, T> {
        Iter {
            inner: self.as_ref().ok(),
        }
    }

    #[inline]
    pub const fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut {
            inner: self.as_mut().ok(),
        }
    }

    // ------- unwrap / expect -------
    #[inline]
    #[track_caller]
    pub fn expect(self, msg: &str) -> T
    where
        U: fmt::Debug,
    {
        match self {
            Ok(t, _) => t,
            Advance(u) => unwrap_failed(msg, &u),
        }
    }

    #[inline(always)]
    #[track_caller]
    pub fn unwrap(self) -> T
    where
        U: fmt::Debug,
    {
        match self {
            Ok(t, _) => t,
            Advance(u) => unwrap_failed("called `Incremental::unwrap()` on an `Partial` value", &u),
        }
    }

    #[inline]
    pub const fn unwrap_or_default(self) -> T
    where
        T: [const] Default + [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(t, _) => t,
            _ => Default::default(),
        }
    }

    /// Returns the `U` value if `Partial`; panics otherwise.
    #[inline]
    #[track_caller]
    pub fn expect_advance(self, msg: &str) -> U
    where
        T: fmt::Debug,
        U: fmt::Debug,
    {
        match self {
            Advance(u) => u,
            Ok(_t, u) => unwrap_failed(msg, &u),
        }
    }

    #[inline]
    #[track_caller]
    pub fn unwrap_advance(self) -> U
    where
        T: fmt::Debug,
        U: fmt::Debug,
    {
        match self {
            Advance(u) => u,
            Ok(_t, u) => unwrap_failed(
                "called `Incremental::unwrap_advance()` on an `Ok` value",
                &u,
            ),
        }
    }

    // ------- boolean combinator methods -------
    #[inline]
    pub const fn and<V>(self, res: Incremental<V, U>) -> Incremental<V, U>
    where
        T: [const] Destruct,
        U: [const] Destruct,
        V: [const] Destruct,
    {
        match self {
            Ok(_, _) => res,
            Advance(u) => Advance(u),
        }
    }

    #[inline]
    pub const fn and_then<V, F>(self, op: F) -> Incremental<V, U>
    where
        F: [const] FnOnce(T) -> Incremental<V, U> + [const] Destruct,
        Self: [const] Destruct,
    {
        match self {
            Ok(t, _) => op(t),
            Advance(u) => Advance(u),
        }
    }

    #[inline]
    pub const fn unwrap_or(self, default: T) -> T
    where
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(t, _) => t,
            _ => default,
        }
    }

    #[inline]
    #[track_caller]
    pub const fn unwrap_or_else<F>(self, op: F) -> T
    where
        F: [const] FnOnce() -> T + [const] Destruct,
        U: [const] Destruct,
        Self: [const] Destruct,
    {
        match self {
            Ok(t, _) => t,
            _ => op(),
        }
    }

    // ------- unsafe unchecked unwraps -------
    #[inline]
    #[track_caller]
    pub const unsafe fn unwrap_unchecked(self) -> T
    where
        Self: [const] Destruct,
    {
        match self {
            Ok(t, _) => t,
            Advance(u) => {
                std::mem::forget(u);
                unsafe { hint::unreachable_unchecked() }
            }
        }
    }

    #[inline]
    #[track_caller]
    pub const unsafe fn unwrap_advance_unchecked(self) -> U
    where
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Advance(u) => u,
            _ => unsafe { hint::unreachable_unchecked() },
        }
    }
}
impl<T, U: Number> Incremental<T, U> {
    pub fn is_zero(&self) -> bool {
        match self {
            Ok(_, u) | Advance(u) => u == &U::ZERO,
        }
    }
}
impl<T, U> Incremental<&T, U> {
    #[inline]
    pub const fn copied(self) -> Incremental<T, U>
    where
        T: Copy,
        Self: [const] Destruct,
    {
        match self {
            Ok(&v, u) => Ok(v, u),
            Advance(u) => Advance(u),
        }
    }

    #[inline]
    pub fn cloned(self) -> Incremental<T, U>
    where
        T: Clone,
    {
        self.map(|t| t.clone())
    }
}

impl<T, U> Incremental<&mut T, U> {
    #[inline]
    pub const fn copied(self) -> Incremental<T, U>
    where
        T: Copy,
        Self: [const] Destruct,
    {
        match self {
            Ok(&mut v, u) => Ok(v, u),
            Advance(u) => Advance(u),
        }
    }

    #[inline]
    pub fn cloned(self) -> Incremental<T, U>
    where
        T: Clone,
    {
        self.map(|t| t.clone())
    }
}

// =========================================================================
// Flatten / Transpose for nested `Incremental` and `Option`
// =========================================================================

impl<T, U> Incremental<Option<T>, U> {
    #[inline]
    pub const fn transpose(self) -> Option<Incremental<T, U>>
    where
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(Some(x), u) => Some(Ok(x, u)),
            Ok(None, u) => Some(Advance(u)),
            Advance(u) => Some(Advance(u)),
        }
    }
}

impl<T, U> Incremental<Incremental<T, U>, U> {
    #[inline]
    pub const fn flatten(self) -> Incremental<T, U>
    where
        Self: [const] Destruct,
    {
        match self {
            Ok(inner, _) => inner,
            Advance(u) => Advance(u),
        }
    }
}

// helper for panic messages
fn unwrap_failed(msg: &str, value: &dyn fmt::Debug) -> ! {
    panic!("{}: {:?}", msg, value)
}

/// An iterator over a reference to the [`std::prelude::rust_2015::Ok`] variant of a [`Result`].
///
/// The iterator yields one value if the result is [`std::prelude::rust_2015::Ok`], otherwise none.
///
/// Created by [`Result::iter`].
#[derive(Debug)]
pub struct Iter<'a, T: 'a> {
    inner: Option<&'a T>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    #[inline]
    fn next(&mut self) -> Option<&'a T> {
        self.inner.take()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.inner.is_some() { 1 } else { 0 };
        (n, Some(n))
    }
}

impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a T> {
        self.inner.take()
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {}

impl<T> FusedIterator for Iter<'_, T> {}

unsafe impl<A> TrustedLen for Iter<'_, A> {}

impl<T> Clone for Iter<'_, T> {
    #[inline]
    fn clone(&self) -> Self {
        Iter { inner: self.inner }
    }
}

/// An iterator over a mutable reference to the [`Ok`] variant of a [`Incremental`].
///
/// Created by [`Incremental::iter_mut`].
#[derive(Debug)]
pub struct IterMut<'a, T: 'a> {
    inner: Option<&'a mut T>,
}

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;

    #[inline]
    fn next(&mut self) -> Option<&'a mut T> {
        self.inner.take()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.inner.is_some() { 1 } else { 0 };
        (n, Some(n))
    }
}

impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a mut T> {
        self.inner.take()
    }
}

impl<T> ExactSizeIterator for IterMut<'_, T> {}

impl<T> FusedIterator for IterMut<'_, T> {}

unsafe impl<A> TrustedLen for IterMut<'_, A> {}

/// An iterator over the value in a [`std::prelude::rust_2015::Ok`] variant of a [`Result`].
///
/// The iterator yields one value if the result is [`std::prelude::rust_2015::Ok`], otherwise none.
///
/// This struct is created by the [`into_iter`] method on
/// [`Result`] (provided by the [`IntoIterator`] trait).
///
/// [`into_iter`]: IntoIterator::into_iter
#[derive(Clone, Debug)]
pub struct IntoIter<T> {
    inner: Option<T>,
}

impl<T> Iterator for IntoIter<T> {
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<T> {
        self.inner.take()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.inner.is_some() { 1 } else { 0 };
        (n, Some(n))
    }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    #[inline]
    fn next_back(&mut self) -> Option<T> {
        self.inner.take()
    }
}

impl<T> ExactSizeIterator for IntoIter<T> {}

impl<T> FusedIterator for IntoIter<T> {}

unsafe impl<A> TrustedLen for IntoIter<A> {}
