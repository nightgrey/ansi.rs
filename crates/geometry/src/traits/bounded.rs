use crate::{Bounds, Line, OrdBy, Point, Rect, Sides, Size, Span};
use number::{Number, TryIntoNumber, Zero};
use std::marker::Destruct;
use std::ops::{Mul, Range};

/// Bounded
///
/// A trait for types with an axis-aligned bounding rectangle in half-open coordinates.
///
/// ```text
/// min_x ┌──────────────┐ max_x
///       │              │
///       │              │
/// min_y └──────────────┘ max_y
/// ```
///
pub const trait Bounded<T: [const] Number = u16> {
    /// Returns the minimum horizontal point of the bounding rectangle.
    fn min_x(&self) -> T;
    /// Returns the minimum vertical point of the bounding rectangle.
    fn min_y(&self) -> T;

    /// Returns the maximum horizontal point of the bounding rectangle.
    fn max_x(&self) -> T;
    /// Returns the maximum vertical point of the bounding rectangle.
    fn max_y(&self) -> T;

    #[inline]
    fn min(&self) -> Point<T> {
        Point::new(self.min_x(), self.min_y())
    }

    #[inline]
    fn max(&self) -> Point<T> {
        Point::new(self.max_x(), self.max_y())
    }

    #[inline]
    fn width(&self) -> T {
        self.max_x().sub(self.min_x())
    }

    #[inline]
    fn height(&self) -> T {
        self.max_y().sub(self.min_y())
    }

    /// The number of cells the bounds cover.
    #[inline]
    fn area(&self) -> usize
    where
        T: [const] TryIntoNumber,
    {
        let width = self.width().into_usize();
        let height = self.height().into_usize();
        width.mul(height)
    }

    #[inline]
    fn is_degenerate(&self) -> bool {
        self.max_x() <= self.min_x() || self.max_y() <= self.min_y()
    }

    #[inline]
    fn rect(&self) -> Rect<T>
    where
        T: [const] Ord + [const] Destruct,
        Point<T>: [const] OrdBy,
    {
        Rect::min_max(self.min(), self.max())
    }

    #[inline]
    fn bounds(&self) -> Bounds<T> {
        Bounds::new(self.min(), self.size())
    }

    #[inline]
    fn origin(&self) -> Point<T> {
        self.min()
    }

    #[inline]
    fn size(&self) -> Size<T> {
        Size {
            width: self.width(),
            height: self.height(),
        }
    }
}
const impl<B: [const] Bounded<N>, N: [const] Number> Bounded<N> for &B {
    fn min_x(&self) -> N {
        B::min_x(self)
    }

    fn min_y(&self) -> N {
        B::min_y(self)
    }

    fn max_x(&self) -> N {
        B::max_x(self)
    }

    fn max_y(&self) -> N {
        B::max_y(self)
    }
}

/// Outer
///
/// Implements methods for retrieving corners, ranges, and diagonals of a bounded geometry.
///
/// Automatically implemented for [`Bounded`].
pub const trait Outer<T: [const] Number>: Bounded<T> {
    /// Returns the top-left corner.
    fn top_left(&self) -> Point<T>;
    /// Returns the top-right corner.
    fn top_right(&self) -> Point<T>;
    /// Returns the bottom-right corner.
    fn bottom_right(&self) -> Point<T>;
    /// Returns the bottom-left corner.
    fn bottom_left(&self) -> Point<T>;

    /// Returns the y-coordinate of the top edge.
    fn top(&self) -> T;
    /// Returns the x-coordinate of the left edge.
    fn left(&self) -> T;
    /// Returns the y-coordinate of the bottom edge.
    fn bottom(&self) -> T;
    /// Returns the x-coordinate of the right edge.
    fn right(&self) -> T;

    #[inline]
    fn range_x(&self) -> Range<T> {
        self.left()..self.right()
    }

    #[inline]
    fn range_y(&self) -> Range<T> {
        self.top()..self.bottom()
    }
}

const impl<T: [const] Number, B: [const] Bounded<T>> Outer<T> for B {
    fn top_left(&self) -> Point<T> {
        self.min()
    }
    fn top_right(&self) -> Point<T> {
        Point::new(self.max_x(), self.min_y())
    }
    fn bottom_right(&self) -> Point<T> {
        self.max()
    }
    fn bottom_left(&self) -> Point<T> {
        Point::new(self.min_x(), self.max_y())
    }

    fn top(&self) -> T {
        self.min_y()
    }
    fn left(&self) -> T {
        self.min_x()
    }
    fn bottom(&self) -> T {
        self.max_y()
    }
    fn right(&self) -> T {
        self.max_x()
    }
}

const impl<T: [const] Number> Bounded<T> for Point<T> {
    fn min_x(&self) -> T {
        self.x
    }
    fn min_y(&self) -> T {
        self.y
    }
    fn max_x(&self) -> T {
        self.x
    }
    fn max_y(&self) -> T {
        self.y
    }

    fn min(&self) -> Point<T> {
        *self
    }
    fn max(&self) -> Point<T> {
        *self
    }

    fn rect(&self) -> Rect<T> {
        Rect::ZERO
    }
}

const impl<T: [const] Number> Bounded<T> for Rect<T> {
    fn min_x(&self) -> T {
        self.min.x
    }
    fn min_y(&self) -> T {
        self.min.y
    }
    fn max_x(&self) -> T {
        self.max.x
    }
    fn max_y(&self) -> T {
        self.max.y
    }

    fn min(&self) -> Point<T> {
        self.min
    }
    fn max(&self) -> Point<T> {
        self.max
    }

    fn rect(&self) -> Rect<T> {
        *self
    }
}

const impl<T: [const] Number> Bounded<T> for Bounds<T> {
    fn min_x(&self) -> T {
        self.origin.x
    }
    fn min_y(&self) -> T {
        self.origin.y
    }
    fn max_x(&self) -> T {
        self.origin.x + self.size.width
    }
    fn max_y(&self) -> T {
        self.origin.y + self.size.height
    }

    fn min(&self) -> Point<T> {
        self.origin
    }

    fn max(&self) -> Point<T> {
        Point {
            x: self.origin.x + self.size.width,
            y: self.origin.y + self.size.height,
        }
    }

    fn width(&self) -> T {
        self.size.width
    }

    fn height(&self) -> T {
        self.size.height
    }

    fn bounds(&self) -> Bounds<T> {
        *self
    }

    fn size(&self) -> Size<T> {
        self.size
    }
}

const impl<T: [const] Number> Bounded<T> for Size<T> {
    fn min_x(&self) -> T {
        T::ZERO
    }
    fn min_y(&self) -> T {
        T::ZERO
    }
    fn max_x(&self) -> T {
        self.width
    }
    fn max_y(&self) -> T {
        self.height
    }

    fn width(&self) -> T {
        self.width
    }
    fn height(&self) -> T {
        self.height
    }
}

const impl<T: [const] Number> Bounded<T> for Sides<T> {
    fn min_x(&self) -> T {
        T::ZERO
    }
    fn min_y(&self) -> T {
        T::ZERO
    }
    fn max_x(&self) -> T {
        self.horizontal
    }
    fn max_y(&self) -> T {
        self.vertical
    }

    fn width(&self) -> T {
        self.horizontal
    }
    fn height(&self) -> T {
        self.vertical
    }
}

// The bounding box of a line is direction-independent: `start`/`end` may be
// in either order, so the box is the component-wise min/max — reporting raw
// endpoints would invert `width()` (and underflow it for unsigned types)
// whenever the line runs right-to-left or bottom-to-top.
const impl<T: [const] Number> Bounded<T> for Line<T>
where
    Point<T>: [const] OrdBy,
{
    fn min_x(&self) -> T {
        self.start.component_min(self.end).x
    }
    fn min_y(&self) -> T {
        self.start.component_min(self.end).y
    }
    fn max_x(&self) -> T {
        self.start.component_max(self.end).x
    }
    fn max_y(&self) -> T {
        self.start.component_max(self.end).y
    }

    fn min(&self) -> Point<T> {
        self.start.component_min(self.end)
    }

    fn max(&self) -> Point<T> {
        self.start.component_max(self.end)
    }
}

const impl<T: [const] Number> Bounded<T> for Span<T> {
    fn min_x(&self) -> T {
        self.x
    }
    fn min_y(&self) -> T {
        self.y
    }
    fn max_x(&self) -> T {
        self.end
    }
    fn max_y(&self) -> T {
        self.y
    }

    fn min(&self) -> Point<T> {
        Point::new(self.x, self.y)
    }

    fn max(&self) -> Point<T> {
        Point {
            x: self.end,
            y: self.y,
        }
    }

    fn width(&self) -> T {
        self.end.sub(self.x)
    }

    fn height(&self) -> T {
        T::ZERO
    }
}
