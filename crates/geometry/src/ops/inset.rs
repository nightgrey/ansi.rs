use crate::{Bounds, Edges, Point, Rect, Size};
use number::{Number, SaturatingAdd, SaturatingSub};

/// Trait for inset operations.
pub trait Inset<T> {
    /// Performs an inset operation.
    fn inset(self, rhs: Edges<T>) -> Self;

    /// Performs a saturating inset operation.
    fn saturating_inset(self, rhs: Edges<T>) -> Self;
}

impl<N: Number + SaturatingAdd<N, Output = N> + SaturatingSub<N, Output = N>> Inset<N> for Size<N> {
    fn inset(self, rhs: Edges<N>) -> Self {
        Size::new(
            self.width.sub(rhs.horizontal()),
            self.height.sub(rhs.vertical()),
        )
    }

    fn saturating_inset(self, rhs: Edges<N>) -> Self {
        Size::new(
            self.width.saturating_sub(rhs.saturating_horizontal()),
            self.height.saturating_sub(rhs.saturating_vertical()),
        )
    }
}

impl<N: Number + SaturatingAdd<N, Output = N> + SaturatingSub<N, Output = N> + Ord> Inset<N>
    for Rect<N>
{
    fn inset(self, rhs: Edges<N>) -> Self {
        let Edges {
            left,
            right,
            top,
            bottom,
        } = rhs;

        Rect::new(
            Point::new(self.min.x.add(left), self.min.y.add(top)),
            Point::new(self.max.x.sub(right), self.max.y.sub(bottom)),
        )
    }

    fn saturating_inset(self, rhs: Edges<N>) -> Self {
        let Edges {
            left,
            right,
            top,
            bottom,
        } = rhs;

        Rect::new(
            Point::new(
                self.min.x.saturating_add(left),
                self.min.y.saturating_add(top),
            ),
            Point::new(
                self.max.x.saturating_sub(right),
                self.max.y.saturating_sub(bottom),
            ),
        )
    }
}

impl<N: Number + SaturatingAdd<N, Output = N> + SaturatingSub<N, Output = N>> Inset<N>
    for Bounds<N>
{
    fn inset(self, rhs: Edges<N>) -> Self {
        Self::new(
            Point::new(self.origin.x.add(rhs.left), self.origin.y.add(rhs.top)),
            Size::new(
                self.size.width.sub(rhs.left).sub(rhs.right),
                self.size.height.sub(rhs.top).sub(rhs.bottom),
            ),
        )
    }

    fn saturating_inset(self, rhs: Edges<N>) -> Self {
        Self::new(
            Point::new(
                self.origin.x.saturating_add(rhs.left),
                self.origin.y.saturating_add(rhs.top),
            ),
            Size::new(
                self.size
                    .width
                    .saturating_sub(rhs.left)
                    .saturating_sub(rhs.right),
                self.size
                    .height
                    .saturating_sub(rhs.top)
                    .saturating_sub(rhs.bottom),
            ),
        )
    }
}
