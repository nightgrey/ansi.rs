use std::ops::{Deref, DerefMut};
use utils::bitflags;

pub struct Tracked<T> { pub previous: T, pub current: T }

impl<T> Tracked<T> {
    pub fn new(value: T) -> Self where T: Default {
        Self { previous: Default::default(), current: value }
    }
    pub fn map<F>(mut self, f: F) -> Self where F: FnOnce(&mut T) -> T {
        self.current = f(&mut self.current);
        self
    }
    pub fn commit(&mut self) {
        std::mem::swap(&mut self.previous, &mut self.current);
    }

    pub fn delta(&self) -> Option<(&T, &T)> { Some((&self.previous, &self.current)) }
}

impl<T: Default> Default for Tracked<T> {
    fn default() -> Self {
        Self { previous: Default::default(), current: Default::default() }
    }
}

impl<T> AsRef<T> for Tracked<T> {
    fn as_ref(&self) -> &T {
        &self.current
    }
}
impl<T> AsMut<T> for Tracked<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut self.current
    }
}
impl<T> Deref for Tracked<T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.current
    }
}
impl<T> DerefMut for Tracked<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.current
    }
}


