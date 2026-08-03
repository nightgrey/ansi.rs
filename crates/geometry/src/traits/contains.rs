use number::Number;
use crate::{Bounded, Point};

/// Tests if a geometry is completely contained within another geometry.
pub const trait Contains<Rhs = Self> {
    fn contains(&self, rhs: &Rhs) -> bool;
}

const impl<B: [const] Bounded<T>, T: [const] Number> Contains<Point<T>> for B {
    fn contains(&self, rhs: &Point<T>) -> bool {
        rhs.x >= self.min_x()
            && rhs.x < self.max_x()
            && rhs.y >= self.min_y()
            && rhs.y < self.max_y()
    }
}
