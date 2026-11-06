use crate::{Bounded, OrdBy, Rect};
use number::Number;
use std::marker::Destruct;

/// Trait for computing the intersection of two geometries.
pub const trait Intersect<N, Rhs = Self> {
    type Output;

    /// Computes the intersection of two geometries.
    ///
    /// Returns `None` if the geometries do not overlap.
    fn try_intersect(&self, rhs: &Rhs) -> Option<Self::Output>;

    /// Computes the intersection of two geometries.
    ///
    /// Returns an empty geometry if the geometries do not overlap.
    fn intersect(&self, rhs: &Rhs) -> Self::Output;

    /// Computes the intersection of two geometries.
    ///
    /// Returns the given value if the geometries do not overlap.
    fn intersect_or(&self, rhs: &Rhs, default: Self::Output) -> Self::Output
    where
        Self::Output: [const] Destruct,
    {
        self.try_intersect(rhs).unwrap_or(default)
    }

    /// Computes the intersection of two geometries.
    ///
    /// If the geometries do not overlap, it returns the [`Default`] value.
    fn intersect_or_default(&self, rhs: &Rhs) -> Self::Output
    where
        Self::Output: [const] Default + [const] Destruct,
    {
        self.intersect_or(rhs, Self::Output::default())
    }
}

/// Trait for computing the union of two geometries.
pub const trait Union<N: [const] Number, Rhs = Self> {
    type Output;

    /// Tries to compute the union of two geometries.
    ///
    /// Returns `None` if either geometry is empty.
    fn try_union(&self, rhs: &Rhs) -> Option<Self::Output>;

    /// Computes the union of two geometries.
    ///
    /// Returns the non-empty one's [`Rect`] if either is degenerate.
    fn union(&self, rhs: &Rhs) -> Self::Output;

    /// Computes the union of two geometries.
    ///
    /// Returns the given value if either geometry is empty.
    fn union_or(&self, rhs: &Rhs, default: Self::Output) -> Self::Output
    where
        Self::Output: [const] Destruct,
    {
        self.try_union(rhs).unwrap_or(default)
    }

    /// Computes the union of two geometries.
    ///
    /// Returns the [`Default`] value if either geometry is empty.
    fn union_or_default(&self, rhs: &Rhs) -> Self::Output
    where
        Self::Output: [const] Default + [const] Destruct,
    {
        self.union_or(rhs, Self::Output::default())
    }
}

pub const trait Boolean<N, Rhs = Self> {
    fn is_disjoint(&self, rhs: &Rhs) -> bool;

    fn is_intersecting(&self, rhs: &Rhs) -> bool {
        !self.is_disjoint(rhs)
    }

    fn is_subset(&self, rhs: &Rhs) -> bool;

    fn is_superset(&self, rhs: &Rhs) -> bool
    where
        Rhs: [const] Boolean<N, Self>,
        Self: Sized,
    {
        rhs.is_subset(self)
    }
}

const impl<T, Rhs, N> Intersect<N, Rhs> for T
where
    T: [const] Bounded<N>,
    Rhs: [const] Bounded<N>,
    N: [const] Number + [const] Ord,
{
    type Output = Rect<N>;

    fn try_intersect(&self, rhs: &Rhs) -> Option<Self::Output> {
        if self.is_degenerate() || rhs.is_degenerate() {
            return None;
        }

        let result = Rect {
            min: self.min().max_component(rhs.min()),
            max: self.max().min_component(rhs.max()),
        };

        if result.min_x() < result.max_x() && result.min_y() < result.max_y() {
            Some(result)
        } else {
            None
        }
    }

    fn intersect(&self, rhs: &Rhs) -> Self::Output {
        self.intersect_or_default(rhs)
    }
}

const impl<N, T, U> Union<N, U> for T
where
    T: [const] Bounded<N>,
    U: [const] Bounded<N>,
    N: [const] Number + [const] Ord,
{
    type Output = Rect<N>;

    fn try_union(&self, rhs: &U) -> Option<Self::Output> {
        if rhs.is_degenerate() {
            return None;
        }

        if self.is_degenerate() {
            return None;
        }

        Some(Rect {
            min: self.min().min_component(rhs.min()),
            max: self.max().max_component(rhs.max()),
        })
    }

    fn union(&self, rhs: &U) -> Self::Output {
        if rhs.is_degenerate() {
            return self.rect();
        }

        if self.is_degenerate() {
            return rhs.rect();
        }

        Rect {
            min: self.min().min_component(rhs.min()),
            max: self.max().max_component(rhs.max()),
        }
    }
}

const impl<T, Rhs, N> Boolean<N, Rhs> for T
where
    T: [const] Bounded<N>,
    Rhs: [const] Bounded<N>,
    N: [const] Number + [const] Ord,
{
    fn is_disjoint(&self, rhs: &Rhs) -> bool {
        self.max_x() <= rhs.min_x()
            || self.min_x() >= rhs.max_x()
            || self.max_y() <= rhs.min_y()
            || self.min_y() >= rhs.max_y()
    }

    fn is_subset(&self, rhs: &Rhs) -> bool {
        rhs.min_x() <= self.min_x()
            && rhs.max_x() >= self.max_x()
            && rhs.min_y() <= self.min_y()
            && rhs.max_y() >= self.max_y()
    }
}
