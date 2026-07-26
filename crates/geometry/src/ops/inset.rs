use number::{SaturatingAdd, SaturatingSub};
use crate::{Bounds, Edges, Point, Size};

pub trait Inset<T> {
    fn inset(self, edges: Edges<T>) -> Self;
}

impl<T: SaturatingAdd<T, Output = T> + SaturatingSub<T, Output = T> + Copy> Inset<T> for Bounds<T> {
    fn inset(self, edges: Edges<T>) -> Self {
        Self::new(
            Point::new(
                self.origin.x.saturating_add(edges.left),
                self.origin.y.saturating_add(edges.top),
            ),
            Size::new(
                self.size.width.saturating_sub(edges.left).saturating_sub(edges.right),
                self.size.height.saturating_sub(edges.top).saturating_sub(edges.bottom),
            ),
        )
    }
}