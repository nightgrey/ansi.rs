use crate::Axis;
use crate::{Bounded, Sides};

/// Project a geometry onto both axes as [`Sides`].
pub const trait Split {
    /// Return the geometry's extents as [`Sides`], where `horizontal` and
    /// `vertical` refer to the screen axes regardless of which one `axis` is.
    fn split(self, axis: Axis) -> Sides;
}

impl<B: Bounded> Split for B {
    fn split(self, axis: Axis) -> Sides {
        match axis {
            Axis::Horizontal => Sides::new(self.width(), self.height()),
            Axis::Vertical => Sides::new(self.height(), self.width()),
        }
    }
}
