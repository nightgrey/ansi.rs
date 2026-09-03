use std::ops::{Deref, DerefMut};

/// A trait for types that can be diffed.
pub trait Compare {
    type Output;

    fn compare(&self, other: &Self) -> Self::Output;
}

/// Handles previous/current state usage, as well as diffing via [`Delta::diff`]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Delta<T> {
    pub previous: T,
    pub current: T,
}

impl<T> Delta<T> {
    pub fn new(value: T) -> Self
    where
        T: Clone,
    {
        Self {
            previous: value.clone(),
            current: value,
        }
    }

    #[inline]
    pub fn is_different(&self) -> bool
    where
        T: PartialEq,
    {
        self.previous != self.current
    }

    /// Replace the current value with a new one, returning the previous value.
    pub fn replace(&mut self, value: T) -> &T
    where
        T: PartialEq,
    {
        self.previous = std::mem::replace(&mut self.current, value);
        &self.previous
    }

    /// Commit the current value as the previous value.
    pub fn commit(&mut self)
    where
        T: Clone + PartialEq,
    {
        if self.previous != self.current {
            self.previous.clone_from(&self.current);
        }
    }
}

// Specific method for `Geometry` – avoids touching `previous` directly.
impl<T: Compare> Delta<T> {
    /// Returns the difference between the current and previous state.
    #[inline]
    pub fn diff(&self) -> T::Output {
        self.current.compare(&self.previous)
    }
}

// Standard Deref/DerefMut to current
impl<T> Deref for Delta<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.current
    }
}
impl<T> DerefMut for Delta<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.current
    }
}
impl<T> AsRef<T> for Delta<T> {
    fn as_ref(&self) -> &T {
        &self.current
    }
}
impl<T> AsMut<T> for Delta<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut self.current
    }
}

impl<T: Clone> From<T> for Delta<T> {
    fn from(value: T) -> Self {
        Self {
            previous: value.clone(),
            current: value,
        }
    }
}
