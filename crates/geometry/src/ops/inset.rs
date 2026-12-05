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

        Rect::min_max(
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

        // `Rect::new` would normalize crossed corners and hand back a flipped,
        // non-empty rect when the inset exceeds a dimension — clamp instead,
        // so an over-inset collapses to a degenerate rect at the inset origin.
        let min = Point::new(
            self.min.x.saturating_add(left),
            self.min.y.saturating_add(top),
        );
        let max = Point::new(
            self.max.x.saturating_sub(right).max(min.x),
            self.max.y.saturating_sub(bottom).max(min.y),
        );

        Rect { min, max }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bounded;

    #[test]
    fn rect_inset_shrinks_from_all_edges() {
        let rect = Rect::min_max(Point::new(0, 0), Point::new(10, 10));
        let inset = rect.saturating_inset(Edges::new(2, 3, 4, 5));

        assert_eq!(inset.min(), Point::new(5, 2));
        assert_eq!(inset.max(), Point::new(7, 6));
    }

    #[test]
    fn rect_saturating_inset_collapses_instead_of_flipping() {
        // An over-inset used to hand back a *flipped, non-empty* rect:
        // `Rect::new` normalizes crossed corners. The clamp must collapse the
        // rect to a degenerate rect at the inset origin.
        let rect = Rect::min_max(Point::new(0, 0), Point::new(10, 10));

        // Exactly covering: degenerate at the inset origin.
        let inset = rect.saturating_inset(Edges::new(5, 5, 5, 5));
        assert_eq!(inset.min(), Point::new(5, 5));
        assert_eq!(inset.max(), Point::new(5, 5));
        assert!(inset.is_degenerate());

        // Over-inset: still clamped to the inset origin.
        let inset = rect.saturating_inset(Edges::new(6, 6, 6, 6));
        assert_eq!(inset.min(), Point::new(6, 6));
        assert_eq!(inset.max(), Point::new(6, 6));
        assert!(inset.is_degenerate());

        // Per-axis independence: over-inset in one axis only.
        let inset = rect.saturating_inset(Edges::new(1, 9, 1, 1));
        assert_eq!(inset.min(), Point::new(1, 1));
        assert_eq!(inset.max(), Point::new(1, 9));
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
