use std::ops::{Deref, DerefMut};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Delta<T> {
    pub current: T,
    pub draft: T,
}

impl<T: Compare> Delta<T> {
    pub fn new(value: T) -> Self
    where
        T: Clone,
    {
        Self {
            current: value.clone(),
            draft: value,
        }
    }

    /// Returns the difference between the current and previous state.
    #[inline]
    pub fn diff(&self) -> T::Output
    where
        T: Compare,
    {
        self.draft.compare(&self.current)
    }

    #[inline]
    pub fn is_eq(&self) -> bool
    where
        T: PartialEq,
    {
        self.current != self.draft
    }

    /// Commit the next value to the current value.
    pub fn commit(&mut self)
    where
        T: Clone + PartialEq,
    {
        if self.current != self.draft {
            self.current.clone_from(&self.draft);
        }
    }
}

// Standard Deref/DerefMut to current
impl<T> Deref for Delta<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.draft
    }
}

impl<T> DerefMut for Delta<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.draft
    }
}

impl<T> AsRef<T> for Delta<T> {
    fn as_ref(&self) -> &T {
        &self.draft
    }
}

impl<T> AsMut<T> for Delta<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut self.draft
    }
}

// Deliberately no `impl<T: Clone> From<T> for Delta<T>`: a blanket `From` over
// a bare type parameter collides with `smallvec`'s
// `From<SmallVec<..>> for Vec<..>` under the current coherence rules (the
// projection in that impl's self type is not normalized during the overlap
// check), which fails the whole crate to compile. `Delta::new` is the exact
// equivalent, and that is what callers use.

impl<T> From<(T, T)> for Delta<T> {
    fn from(value: (T, T)) -> Self {
        Self {
            current: value.0,
            draft: value.1,
        }
    }
}

/// A trait for types that can be compared.
pub trait Compare {
    type Output;

    fn compare(&self, other: &Self) -> Self::Output;
}
