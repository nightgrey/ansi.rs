use std::ops::{Deref, DerefMut};

/// A value paired with what it was at the last [`commit`](Tracked::commit).
///
/// This exists so `last_*` fields don't: there is exactly one `Tracked` in
/// the system (`Program::geometry`), every stage downstream is a function of
/// the current value plus the change since the previous one.
///
/// [`Deref`]/[`DerefMut`] target `current`, so reading and editing are
/// ordinary field access; `previous` is only reachable through
/// [`previous`](Tracked::previous) and [`delta`](Tracked::delta).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tracked<T> {
    previous: T,
    current: T,
}

impl<T: Clone> Tracked<T> {
    /// Seeds both halves with `value`, so a freshly created `Tracked` reports
    /// *no* change. The first real state (a `resize`, a `set_mode`) is what
    /// makes the first frame dirty.
    pub fn new(value: T) -> Self {
        Self {
            previous: value.clone(),
            current: value,
        }
    }

    /// Marks the current value as delivered: subsequent comparisons are
    /// against it.
    ///
    /// Deliberately not a `Drop` guard — it must *not* run on the error path.
    /// "We told the terminal something we didn't" is the worst class of bug
    /// here.
    pub fn commit(&mut self) {
        self.previous.clone_from(&self.current);
    }
}

impl<T> Tracked<T> {
    #[inline]
    pub fn get(&self) -> &T {
        &self.current
    }

    #[inline]
    pub fn edit(&mut self) -> &mut T {
        &mut self.current
    }

    #[inline]
    pub fn previous(&self) -> &T {
        &self.previous
    }
}

impl<T: PartialEq> Tracked<T> {
    /// Whether anything changed since the last commit.
    #[inline]
    pub fn changed(&self) -> bool {
        self.previous != self.current
    }

    /// `(previous, current)` when they differ.
    pub fn delta(&self) -> Option<(&T, &T)> {
        self.changed().then_some((&self.previous, &self.current))
    }
}

impl<T: Clone + PartialEq> Tracked<T> {
    /// Replaces the current value, reporting whether it actually moved.
    pub fn set(&mut self, value: T) -> bool {
        let changed = self.current != value;
        self.current = value;
        changed
    }
}

impl<T: Default> Default for Tracked<T> {
    fn default() -> Self {
        Self {
            previous: T::default(),
            current: T::default(),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_advances_previous_without_moving_current() {
        // The bug this replaces: `commit` implemented as `swap`, which
        // restores the *old* value into `current` — every commit undid the
        // frame it was supposed to acknowledge.
        let mut t = Tracked::new(1u8);
        assert!(!t.changed());

        assert!(t.set(2));
        assert!(t.changed());
        assert_eq!(t.delta(), Some((&1, &2)));

        t.commit();
        assert_eq!(*t.get(), 2, "current survives the commit");
        assert_eq!(*t.previous(), 2);
        assert!(!t.changed());
    }

    #[test]
    fn setting_the_same_value_is_not_a_change() {
        let mut t = Tracked::new(7u8);
        assert!(!t.set(7));
        assert!(!t.changed());
    }
}
