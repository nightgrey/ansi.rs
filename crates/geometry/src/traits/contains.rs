use crate::Bounded;
use number::Number;
use std::marker::Destruct;

/// Tests if a geometry is completely contained within another geometry.
pub const trait Contains<N: Number, Rhs = Self> {
    fn contains(&self, rhs: Rhs) -> bool;
}

const impl<N: [const] Number, Lhs: [const] Bounded<N>, Rhs: [const] Bounded<N> + [const] Destruct>
    Contains<N, Rhs> for Lhs
{
    fn contains(&self, rhs: Rhs) -> bool {
        rhs.min_x() >= self.min_x()
            && rhs.max_x() < self.max_x()
            && rhs.min_y() >= self.min_y()
            && rhs.max_y() < self.max_y()
    }
}
