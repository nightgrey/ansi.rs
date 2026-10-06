use std::ops;
use crate::{Buffer, BufferIndex, BufferIndexExt, BufferIndexMany, BufferIndexIter};
use geometry::{Point, PointLike, Resolve, Row};

pub trait BufferIndexNavigation {
    type Output: BufferIndexNavigation;

    /// Returns the right edge, i.e. end of this row.
    fn right(self, context: &Buffer) -> Self::Output;

    /// Returns the left edge, i.e. start of this row.
    fn left(self, context: &Buffer) -> Self::Output;

    /// Returns the top edge, i.e. start of this col.
    fn top(self, context: &Buffer) -> Self::Output;

    /// Returns the bottom edge, i.e. end of this col.
    fn bottom(self, context: &Buffer) -> Self::Output;
}

/// Grid navigation for buffer indices.
///
/// The methods operate on the *linear* representation of the index and
/// preserve its length (for ranges) or move a single cell. All returned
/// indices are computed without bounds checking; they may lie outside the
/// buffer, which is allowed for later validation by the caller.
pub trait BufferIndexStep {
    type Output: BufferIndexStep;

    /// Moves the index forward by `by` cells (linear order).
    fn forward(self, by: u16, context: &Buffer) -> Self::Output;
    /// Moves the index backward by `by` cells (linear order).
    fn backward(self, by: u16, context: &Buffer) -> Self::Output;
}

// ---------------------------------------------------------------------------
// Implementations for single‑cell indices: BufferIndexEdges + BufferIndexStep
// ---------------------------------------------------------------------------

impl BufferIndexNavigation for usize {
    type Output = usize;

    fn right(self, context: &Buffer) -> Self::Output {
        let width = context.width() as usize;
        (self / width) * width + (width - 1)
    }

    fn left(self, context: &Buffer) -> Self::Output {
        let width = context.width() as usize;
        (self / width) * width
    }

    fn top(self, context: &Buffer) -> Self::Output {
        self % context.width() as usize
    }

    fn bottom(self, context: &Buffer) -> Self::Output {
        let width = context.width() as usize;
        let height = context.height() as usize;
        (height - 1) * width + (self % width)
    }
}

impl BufferIndexNavigation for u16 {
    type Output = u16;

    fn right(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::right(self as usize, context) as u16
    }

    fn left(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::left(self as usize, context) as u16
    }

    fn top(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::top(self as usize, context) as u16
    }

    fn bottom(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::bottom(self as usize, context) as u16
    }
}
impl BufferIndexNavigation for i32 {
    type Output = usize;

    fn right(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::right(self as usize, context)
    }

    fn left(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::left(self as usize, context)
    }

    fn top(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::top(self as usize, context)
    }

    fn bottom(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::bottom(self as usize, context)
    }
}

impl BufferIndexNavigation for Point {
    type Output = Point;

    fn right(self, context: &Buffer) -> Self::Output {
        let flat: usize = context.resolve(self);
        BufferIndexNavigation::right(flat, context).to_point(context)
    }

    fn left(self, context: &Buffer) -> Self::Output {
        let flat: usize = context.resolve(self);
        BufferIndexNavigation::left(flat, context).to_point(context)
    }

    fn top(self, context: &Buffer) -> Self::Output {
        let flat: usize = context.resolve(self);
        BufferIndexNavigation::top(flat, context).to_point(context)
    }

    fn bottom(self, context: &Buffer) -> Self::Output {
        let flat: usize = context.resolve(self);
        BufferIndexNavigation::bottom(flat, context).to_point(context)
    }
}

impl BufferIndexNavigation for PointLike<u16> {
    type Output = PointLike<u16>;

    fn right(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::right(Point::from(self), context).into()
    }

    fn left(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::left(Point::from(self), context).into()
    }

    fn top(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::top(Point::from(self), context).into()
    }

    fn bottom(self, context: &Buffer) -> Self::Output {
        BufferIndexNavigation::bottom(Point::from(self), context).into()
    }
}

impl BufferIndexNavigation for Row {
    type Output = Point;

    fn right(self, context: &Buffer) -> Self::Output {
        Point::new(context.width, self.into_inner())
    }

    fn left(self, _context: &Buffer) -> Self::Output {
        Point::new(0, self.into_inner())
    }

    fn top(self, _context: &Buffer) -> Self::Output {
        Point::ZERO
    }

    fn bottom(self, context: &Buffer) -> Self::Output {
        Point::new(0, context.height)
    }
}

