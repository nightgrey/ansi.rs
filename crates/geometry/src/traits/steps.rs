use crate::Bounded;
use crate::{Point, Resolve};
use number::{CheckedAdd, CheckedSub, Number, TryIntoNumber};
use std::iter::FusedIterator;

pub const trait Step<T> {
    /// Number of row-major steps from `start` to `end`.
    ///
    /// Returns `(n, Some(n))` when `start <= end` within bounds,
    /// or `(0, None)` when `start > end`.

    fn steps_between(&self, start: T, end: T) -> (usize, Option<usize>);

    /// Move `count` steps forward in row-major order, or `None` if out of bounds.

    fn forward_checked(&self, start: T, count: usize) -> Option<T>;

    /// Like `forward_checked`, but panics on overflow.
    #[inline(always)]
    fn forward(&self, start: T, count: usize) -> T {
        self.forward_checked(start, count)
            .expect("overflow in Step::forward")
    }

    /// Like `forward_checked`, without bounds checking.
    ///
    /// # Safety
    /// The result must remain within bounds.
    #[inline(always)]
    unsafe fn forward_unchecked(&self, start: T, count: usize) -> T {
        self.forward(start, count)
    }

    /// Move `count` steps backward in row-major order, or `None` if out of bounds.

    fn backward_checked(&self, start: T, count: usize) -> Option<T>;

    /// Like `backward_checked`, but panics on underflow.
    #[inline(always)]
    fn backward(&self, start: T, count: usize) -> T {
        self.backward_checked(start, count)
            .expect("underflow in Step::backward")
    }

    /// Like `backward_checked`, without bounds checking.
    ///
    /// # Safety
    /// The result must remain within bounds.
    #[inline(always)]
    unsafe fn backward_unchecked(&self, start: T, count: usize) -> T {
        self.backward(start, count)
    }
}
impl<N: Number + CheckedSub + CheckedAdd<N, Output = N>, B: Bounded<N>> Step<Point<N>> for B {
    fn steps_between(&self, start: Point<N>, end: Point<N>) -> (usize, Option<usize>) {
        if start > end {
            return (0, None);
        }
        let current: N = self.resolve(start);
        let remaining: N = self.resolve(end);

        let dist = remaining - current;

        let dist_usize = dist.into_usize();

        (dist_usize, Some(dist_usize))
    }

    fn forward_checked(&self, start: Point<N>, count: usize) -> Option<Point<N>> {
        // Fast path for single step (Iterator usage).
        if count == 1 {
            let mut next = start;
            next.x += N::ONE;

            if next.x >= self.max_x() {
                next.x = self.min_x();
                next.y += N::ONE;

                if next.y >= self.max_y() {
                    return None;
                }
            }

            return Some(next);
        }

        // General path for arbitrary steps.
        let index: N = self.resolve(start);
        let index = index.checked_add(N::from_usize(count))?;
        if index >= N::from_usize(self.area()) {
            return None;
        }

        Some(self.resolve(index.into_usize()))
    }

    fn backward_checked(&self, start: Point<N>, count: usize) -> Option<Point<N>> {
        let count = N::from_usize(count);

        // Fast path: stay on the same row.
        if start.y < self.max_y() && count <= (start.y - self.min_y()) {
            return Some(Point::new(start.x, start.y - count));
        }
        // General path: linearize through the exclusive end.
        let idx = if start >= self.max() {
            self.area()
        } else {
            self.resolve(start)
        };
        let target = idx.checked_sub(count.into_usize())?;
        Some(self.resolve(target.into_usize()))
    }
}

/// Double-ended iterator over steppable coordinates in bounded geometry.
#[derive(Copy, Debug, Clone)]
pub struct Steps<N: Number, B: Bounded<N>> {
    context: B,
    front: Point<N>,
    back: Point<N>,
}

impl<N: Number, B: Bounded<N>> Steps<N, B> {
    pub fn new(context: B) -> Self {
        let front = if context.is_degenerate() {
            context.max()
        } else {
            context.min()
        };
        let back = context.max();

        Self {
            context,
            front,
            back,
        }
    }
}
impl<N: Number + CheckedSub + CheckedAdd<N, Output = N >, B: Bounded<N> + Step<Point<N>>> Iterator for Steps<N, B> {
    type Item = Point<N>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        let next = self.front;

        match self.context.forward_checked(next, 1) {
            Some(next) => self.front = next,
            None => self.front = self.back,
        }

        Some(next)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.front >= self.back {
            return (0, Some(0));
        }

        let current: usize = self.context.resolve(self.front);
        let remaining = self.context.area();
        let count = remaining - current;

        (count, Some(count))
    }

    #[inline]
    fn count(self) -> usize {
        if self.front >= self.back {
            return 0;
        }
        let current: usize = self.context.resolve(self.front);
        let remaining = self.context.area();

        remaining - current
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }

        if let Some(plus_n) = self.context.forward_checked(self.front, n)
            && plus_n < self.context.max()
        {
            self.front = self
                .context
                .forward_checked(plus_n, 1)
                .expect("`Step` invariants not upheld");
            return Some(plus_n);
        }

        None
    }

    fn for_each<F>(self, mut f: F)
    where
        Self: Sized,
        F: FnMut(Self::Item),
    {
        if self.front >= self.back {
            return;
        }
        let mut point = self.front;
        while point.y < self.context.max_y() {
            while point.x < self.context.max_x() {
                f(point);
                point.x += N::ONE;
            }
            point.x = self.context.min_x();
            point.y += N::ONE;
        }
    }

    fn fold<Acc, F>(self, init: Acc, mut f: F) -> Acc
    where
        F: FnMut(Acc, Self::Item) -> Acc,
    {
        if self.front >= self.back {
            return init;
        }
        let mut acc = init;
        let mut pos = self.front;
        while pos.y < self.context.max_y() {
            while pos.x < self.context.max_x() {
                acc = f(acc, pos);
                pos.x += N::ONE;
            }
            pos.x = self.context.min_x();
            pos.y += N::ONE;
        }
        acc
    }

    fn max(mut self) -> Option<Self::Item> {
        self.next_back()
    }

    #[inline]
    fn min(mut self) -> Option<Self::Item> {
        self.next()
    }

    #[inline]
    fn is_sorted(self) -> bool {
        true
    }
}
impl<N: Number + CheckedSub + CheckedAdd<N, Output = N>, B: Bounded<N>> DoubleEndedIterator
    for Steps<N, B>
{
    #[inline]
    fn next_back(&mut self) -> Option<Point<N>> {
        if self.front >= self.back {
            return None;
        }
        if let Some(prev) = self.context.backward_checked(self.back, 1) {
            self.back = prev;
            Some(prev)
        } else {
            let last = self.front;
            self.front = self.back;
            Some(last)
        }
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<Point<N>> {
        if self.front >= self.back {
            return None;
        }

        if let Some(minus_n) = self.context.backward_checked(self.back, n)
            && minus_n < self.context.max()
        {
            self.back = self
                .context
                .backward_checked(minus_n, 1)
                .expect("`Step` invariants not upheld");
            return Some(minus_n);
        }

        None
    }
}
impl<N: Number, B: Bounded<N>> ExactSizeIterator for Steps<N, B> where Self: Iterator {}
impl<N: Number, B: Bounded<N>> FusedIterator for Steps<N, B> where Self: Iterator {}

// #[cfg(test)]
// mod tests {
//     use super::*;
//     use crate::{Translate};
//
//     #[cfg(test)]
//     mod off_by_one {
//         use super::*;
//
//         // #[test]
//         // @TODO: Fix this test
//         fn from_0() {
//             for x in 0..2 {
//                 for y in 0..2 {
//                     let bounds = Rect::bounds(Point::new(0, 0), Point::new(x, y));
//
//                     let area = bounds.len();
//                     let len = bounds.steps().collect::<Vec<_>>().len();
//                     let count = bounds.steps().count();
//                     let size_hint = bounds.steps().size_hint().1.unwrap_or(0);
//
//                     assert_eq!(
//                         area, len,
//                         "Rect len mismatch: {area} != {len}. bounds={bounds:?}"
//                     );
//                     assert_eq!(
//                         area, count,
//                         "Rect count mismatch: {area} != {count}. bounds={bounds:?}"
//                     );
//                     assert_eq!(
//                         area, size_hint,
//                         "Rect size hint mismatch: {area} != {size_hint}. bounds={bounds:?}"
//                     );
//                 }
//             }
//         }
//
//         #[test]
//         fn from_1() {
//             for x in 1..2 {
//                 for y in 1..3 {
//                     let bounds = Rect::bounds(Point::new(1, 1), Point::new(x, y));
//
//                     let area = bounds.len();
//                     let len = bounds.steps().collect::<Vec<_>>().len().saturating_sub(1);
//                     let count = bounds.steps().count();
//                     let size_hint = bounds.steps().size_hint().1.unwrap_or(0);
//
//                     assert_eq!(area, len, "area {area} != {len}. bounds={bounds:?}");
//                     assert_eq!(area, count, "area {area} != {count}. bounds={bounds:?}");
//                     assert_eq!(
//                         area, size_hint,
//                         "area {area} != {size_hint}. bounds={bounds:?}"
//                     );
//                 }
//             }
//         }
//
//         #[test]
//         fn to_plus_one() {
//             for x in 0..3 {
//                 for y in 0..3 {
//                     let bounds = Rect::bounds(Point::new(x, y), Point::new(x + 1, y + 1));
//
//                     let area = bounds.len();
//                     let len = bounds.steps().collect::<Vec<_>>().len();
//                     let count = bounds.steps().count();
//                     let size_hint = bounds.steps().size_hint().1.unwrap_or(0);
//
//                     assert_eq!(area, len, "area {area} != {len}. bounds={bounds:?}");
//                     assert_eq!(area, count, "area {area} != {count}. bounds={bounds:?}");
//                     assert_eq!(
//                         area, size_hint,
//                         "area {area} != {size_hint}. bounds={bounds:?}"
//                     );
//                 }
//             }
//         }
//     }
//
//     #[test]
//     fn test_steps_basic() {
//         let bounds = Rect::bounds(Point::new(0, 0), Point::new(2, 3));
//         let positions: Vec<_> = bounds.steps().collect();
//
//         assert_eq!(positions.len(), 6); // 2 rows * 3 cols
//
//         // Check row-major order
//         assert_eq!(positions[0], Point::new(0, 0));
//         assert_eq!(positions[1], Point::new(0, 1));
//         assert_eq!(positions[2], Point::new(0, 2));
//         assert_eq!(positions[3], Point::new(1, 0));
//         assert_eq!(positions[4], Point::new(1, 1));
//         assert_eq!(positions[5], Point::new(1, 2));
//     }
//
//     #[test]
//     fn test_steps_empty_width() {
//         let bounds = Rect::bounds(Point::new(0, 5), Point::new(0, 5));
//         assert_eq!(bounds.steps().count(), 0);
//     }
//
//     #[test]
//     fn test_steps_empty_height() {
//         let bounds = Rect::bounds(Point::new(5, 0), Point::new(5, 1));
//         assert_eq!(bounds.steps().count(), 0);
//     }
//
//     #[test]
//     fn test_steps_single_cell() {
//         let bounds = Rect::bounds(Point::new(5, 10), Point::new(6, 11));
//         let positions: Vec<_> = bounds.steps().collect();
//
//         assert_eq!(positions.len(), 1);
//         assert_eq!(positions[0], Point::new(5, 10));
//     }
//
//     #[test]
//     fn test_steps_size_hint() {
//         let bounds = Rect::bounds(Point::new(0, 0), Point::new(3, 4));
//         let iter = bounds.steps();
//         let (min, max) = iter.size_hint();
//
//         assert_eq!(min, 12);
//         assert_eq!(max, Some(12));
//     }
//
//     #[test]
//     fn test_steps_exact_size() {
//         let bounds = Rect::bounds(Point::new(0, 0), Point::new(5, 10));
//         let iter = bounds.steps();
//
//         assert_eq!(iter.count(), 50);
//     }
//
//     #[test]
//     fn test_bounds_into_iter() {
//         let bounds = Rect::bounds(Point::new(0, 0), Point::new(2, 2));
//         let count = bounds.steps().count();
//         assert_eq!(count, 4);
//     }
//
//     #[test]
//     fn test_bounds_into_iter_ref() {
//         let bounds = Rect::bounds(Point::new(0, 0), Point::new(3, 3));
//         let count = (bounds).steps().count();
//         assert_eq!(count, 9);
//     }
// }
