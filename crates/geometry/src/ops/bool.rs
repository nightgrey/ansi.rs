use std::marker::Destruct;
use number::Number;
use crate::{Bounded, Compare, Point, Rect};

pub const trait Intersect<N, Rhs = Self> {
    type Output;

    fn try_intersect(&self, rhs: &Rhs) -> Option<Self::Output>;

    fn intersect(&self, rhs: &Rhs) -> Self::Output;

    fn intersect_or(&self, rhs: &Rhs, default: Self::Output) -> Self::Output where Self::Output: [const] Destruct {
        self.try_intersect(rhs).unwrap_or(default)
    }

    fn intersect_or_default(&self, rhs: &Rhs) -> Self::Output where Self::Output: [const] Default + [const] Destruct {
        self.intersect_or(rhs, Self::Output::default())
    }
}

pub const trait Union<N: [const] Number, Rhs = Self> {
    type Output;

    fn union(&self, rhs: &Rhs) -> Self::Output;
}

const impl<T, Rhs, N> Intersect<N, Rhs> for T
where
    T: [const] Bounded<N>,
    Rhs: [const] Bounded<N>,
    N: [const] Number + [const] Ord,
{
    type Output = Rect<N>;


    fn try_intersect(&self, rhs: &Rhs) -> Option<Self::Output> {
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

    fn intersect(&self, other: &Rhs) -> Self::Output {
        self.try_intersect(other).unwrap_or_default()
    }
}


const impl<N, T, U> Union<N, U> for T
where
    T: [const] Bounded<N>,
    U: [const] Bounded<N>,
    N: [const] Number + [const] Ord,
{
    type Output = Rect<N>;

    fn union(&self, rhs: &U) -> Self::Output {

        if rhs.is_empty() {
            return self.rect();
        }

        if self.is_empty() {
             return rhs.rect();
        }

        Rect {
            min: self.min().min_component(rhs.min()),
            max: self.max().max_component(rhs.max()),
        }
    }
}