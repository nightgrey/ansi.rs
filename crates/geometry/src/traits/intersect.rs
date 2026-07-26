use std::marker::Destruct;
use number::Number;
use crate::{Bounded, Rect};
use crate::traits::ops::{Compare, Map};

pub const trait Intersect<N: [const] Number, Rhs = Self> {
    type Output;

    fn intersect(&self, rhs: &Rhs) -> Self::Output;

    fn try_intersect(&self, rhs: &Rhs) -> Option<Self::Output>;

    fn clip(&self, rhs: &Rhs) -> Rhs::Output
    where
        Rhs: [const] Intersect<N, Self>,
        Self: Sized,
    {
        rhs.intersect(self)
    }
    
    fn try_clip(&self, rhs: &Rhs) -> Option<Rhs::Output>
    where
        Rhs: [const] Intersect<N, Self>,
        Self: Sized,
    {
        rhs.try_intersect(self)
    }
}


const impl<T, Rhs, N> Intersect<N, Rhs> for T
where
    T: [const] Bounded<N>,
    Rhs: [const] Bounded<N>,
    N: [const] Number + [const] Ord + Copy + [const] Destruct, // or just `T: Ord + Copy + Default`
{
    type Output = Rect<N>;

    fn intersect(&self, other: &Rhs) -> Self::Output {
        self.try_intersect(other).unwrap_or_default()
    }

    fn try_intersect(&self, rhs: &Rhs) -> Option<Self::Output> {
        let min = self.min().max(rhs.min());
        let max = self.max().min(rhs.max());

        Rect::try_new(min, max)
    }

    fn clip(&self, rhs: &Rhs) -> Rhs::Output
    where
        Rhs: [const] Intersect<N, Self>,
        Self: Sized,
    {
        rhs.intersect(self)
    }
}