use std::ops::{Deref, DerefMut};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Delta<T> {
    pub previous: T,
    pub next: T,
}

impl<T> Delta<T> {
    pub fn new(value: T) -> Self
    where
        T: Clone,
    {
        Self {
            previous: value.clone(),
            next: value,
        }
    }

    /// Returns the difference between the current and previous state.
    #[inline]
    pub fn compare(&self) -> T::Output
    where
        T: Compare,
    {
        self.next.compare(&self.previous)
    }

    #[inline]
    pub fn is_eq(&self) -> bool
    where
        T: PartialEq,
    {
        self.previous != self.next
    }

    /// Commit the next value to the current value.
    pub fn commit(&mut self)
    where
        T: Clone + PartialEq,
    {
        if self.previous != self.next {
            self.previous.clone_from(&self.next);
        }
    }
}

// Standard Deref/DerefMut to current
impl<T> Deref for Delta<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.next
    }
}

impl<T> DerefMut for Delta<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.next
    }
}

impl<T> AsRef<T> for Delta<T> {
    fn as_ref(&self) -> &T {
        &self.next
    }
}

impl<T> AsMut<T> for Delta<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut self.next
    }
}

impl<T: Clone> From<T> for Delta<T> {
    fn from(value: T) -> Self {
        Self {
            previous: value.clone(),
            next: value,
        }
    }
}

impl<T> From<(T, T)> for Delta<T> {
    fn from(value: (T, T)) -> Self {
        Self {
            previous: value.0,
            next: value.1,
        }
    }
}

/// A trait for types that can be compared.
pub trait Compare {
    type Output;

    fn compare(&self, other: &Self) -> Self::Output;
}
