use crate::{Buffer, Cell};
use geometry::{Bounded, Point, PointLike, Row, Size};
use std::ops::*;
use std::slice::SliceIndex;

mod slice_index {
    use super::*;
    pub trait BufferSliceIndex: Clone {
        type Output: ?Sized;
        type SliceIndex: SliceIndex<[Cell], Output = <Self as BufferSliceIndex>::Output>;

        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex;
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>);
        fn into_range(self, context: &Buffer) -> Range<usize>;
        fn is_within(&self, context: &Buffer) -> bool;
    }

    impl BufferSliceIndex for usize {
        type Output = Cell;
        type SliceIndex = usize;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            self
        }

        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }

    impl BufferSliceIndex for i32 {
        type Output = Cell;
        type SliceIndex = usize;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            self as usize
        }

        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self as usize, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self as usize, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(&((*self) as usize), context.size())
        }
    }
    impl BufferSliceIndex for Point {
        type Output = Cell;
        type SliceIndex = usize;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            BufferIndexOf::index_of(self, context.size())
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }

    impl BufferSliceIndex for PointLike {
        type Output = Cell;
        type SliceIndex = usize;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            BufferIndexOf::index_of(self, context.size())
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }

    impl BufferSliceIndex for Row {
        type Output = [Cell];
        type SliceIndex = Range<usize>;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }
    impl<T: BufferIndexOf<usize>> BufferSliceIndex for Range<T> {
        type Output = [Cell];
        type SliceIndex = Range<usize>;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            self.start.index_of(context.size())..self.end.index_of(context.size())
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }
    impl<T: BufferIndexOf<usize>> BufferSliceIndex for RangeInclusive<T> {
        type Output = [Cell];
        type SliceIndex = RangeInclusive<usize>;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            self.start().clone().index_of(context.size())
                ..=self.end().clone().index_of(context.size())
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }
    impl<T: BufferIndexOf<usize>> BufferSliceIndex for RangeTo<T> {
        type Output = [Cell];
        type SliceIndex = RangeTo<usize>;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            ..self.end.index_of(context.size())
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }
    impl<T: BufferIndexOf<usize>> BufferSliceIndex for RangeToInclusive<T> {
        type Output = [Cell];
        type SliceIndex = RangeToInclusive<usize>;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            ..=self.end.index_of(context.size())
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }
    impl<T: BufferIndexOf<usize>> BufferSliceIndex for RangeFrom<T> {
        type Output = [Cell];
        type SliceIndex = RangeFrom<usize>;

        #[inline]
        fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
            self.start.index_of(context.size())..
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }
    impl BufferSliceIndex for RangeFull {
        type Output = [Cell];
        type SliceIndex = RangeFull;

        #[inline]
        fn into_slice_index(self, _: &Buffer) -> RangeFull {
            ..
        }
        #[inline]
        fn into_bounds(self, context: &Buffer) -> (Bound<usize>, Bound<usize>) {
            BufferBoundsOf::bounds_of(self, context.size())
        }
        #[inline]
        fn into_range(self, context: &Buffer) -> Range<usize> {
            BufferRangeOf::range_of(self, context.size())
        }
        #[inline]
        fn is_within(&self, context: &Buffer) -> bool {
            BufferWithin::is_within(self, context.size())
        }
    }
}
mod range {
    use super::*;
    use std::slice::range;

    pub trait BufferRangeOf: BufferBoundsOf<usize> + Clone {
        fn range_of(self, context: Size) -> Range<usize> {
            range(self.bounds_of(context), ..context.area())
        }
    }

    impl<T: BufferIndexOf<usize>> BufferRangeOf for T {
        fn range_of(self, context: Size) -> Range<usize> {
            let index = self.index_of(context);
            index..index + 1
        }
    }

    impl BufferRangeOf for Row {
        fn range_of(self, context: Size) -> Range<usize> {
            let width = context.width as usize;
            let start = (self.into_inner() as usize * width);
            start..start + width
        }
    }

    // Range
    impl<T: BufferIndexOf<usize>> BufferRangeOf for Range<T> {
        fn range_of(self, context: Size) -> Range<usize> {
            self.start.index_of(context)..self.end.index_of(context)
        }
    }

    impl<T: BufferIndexOf<usize>> BufferRangeOf for RangeInclusive<T> {
        fn range_of(self, context: Size) -> Range<usize> {
            self.start().clone().index_of(context)..self.end().clone().index_of(context) + 1
        }
    }

    impl<T: BufferIndexOf<usize>> BufferRangeOf for RangeTo<T> {
        fn range_of(self, context: Size) -> Range<usize> {
            0..self.end.index_of(context)
        }
    }

    impl<T: BufferIndexOf<usize>> BufferRangeOf for RangeToInclusive<T> {
        fn range_of(self, context: Size) -> Range<usize> {
            0..self.end.index_of(context) + 1
        }
    }

    impl<T: BufferIndexOf<usize>> BufferRangeOf for RangeFrom<T> {
        fn range_of(self, context: Size) -> Range<usize> {
            self.start.index_of(context)..context.area()
        }
    }

    impl BufferRangeOf for RangeFull {
        fn range_of(self, context: Size) -> Range<usize> {
            0..context.area()
        }
    }
}

mod bounds {
    use super::*;

    pub trait BufferBoundsOf<U>: Clone {
        fn bounds_of(self, context: Size) -> (Bound<U>, Bound<U>);
    }

    impl<T: BufferIndexOf<U>, U> BufferBoundsOf<U> for T {
        fn bounds_of(self, context: Size) -> (Bound<U>, Bound<U>) {
            (
                Bound::Included(self.clone().index_of(context)),
                Bound::Included(self.index_of(context)),
            )
        }
    }

    impl BufferBoundsOf<usize> for Row {
        fn bounds_of(self, context: Size) -> (Bound<usize>, Bound<usize>) {
            let width = (context.width()) as usize;
            let start = (self.into_inner() as usize * width);
            (Bound::Included(start), Bound::Excluded(start + width))
        }
    }
    impl BufferBoundsOf<Point> for Row {
        fn bounds_of(self, context: Size) -> (Bound<Point>, Bound<Point>) {
            let y = self.into_inner();

            (
                Bound::Included(Point::new(0, y)),
                Bound::Excluded(Point::new(0, y + 1)),
            )
        }
    }
    impl BufferBoundsOf<PointLike> for Row {
        fn bounds_of(self, context: Size) -> (Bound<PointLike>, Bound<PointLike>) {
            let y = self.into_inner();
            (Bound::Included((0, y)), Bound::Excluded((0, y + 1)))
        }
    }
    impl BufferBoundsOf<u16> for Row {
        fn bounds_of(self, context: Size) -> (Bound<u16>, Bound<u16>) {
            let width = (context.width());
            let start = (self.into_inner() * width);
            (Bound::Included(start), Bound::Excluded(start + width))
        }
    }

    // Range
    impl<T: BufferIndexOf<U>, U> BufferBoundsOf<U> for Range<T> {
        fn bounds_of(self, context: Size) -> (Bound<U>, Bound<U>) {
            (
                Bound::Included(self.start.index_of(context)),
                Bound::Excluded(self.end.index_of(context)),
            )
        }
    }

    impl<T: BufferIndexOf<U>, U> BufferBoundsOf<U> for RangeInclusive<T> {
        fn bounds_of(self, context: Size) -> (Bound<U>, Bound<U>) {
            (
                Bound::Included(self.start().clone().index_of(context)),
                Bound::Included(self.end().clone().index_of(context)),
            )
        }
    }

    impl<T: BufferIndexOf<U>, U> BufferBoundsOf<U> for RangeTo<T> {
        fn bounds_of(self, context: Size) -> (Bound<U>, Bound<U>) {
            (
                Bound::Unbounded,
                Bound::Excluded(self.end.index_of(context)),
            )
        }
    }

    impl<T: BufferIndexOf<U>, U> BufferBoundsOf<U> for RangeToInclusive<T> {
        fn bounds_of(self, context: Size) -> (Bound<U>, Bound<U>) {
            (
                Bound::Unbounded,
                Bound::Included(self.end.index_of(context)),
            )
        }
    }

    impl<T: BufferIndexOf<U>, U> BufferBoundsOf<U> for RangeFrom<T> {
        fn bounds_of(self, context: Size) -> (Bound<U>, Bound<U>) {
            (
                Bound::Included(self.start.index_of(context)),
                Bound::Unbounded,
            )
        }
    }

    impl BufferBoundsOf<usize> for RangeFull {
        fn bounds_of(self, context: Size) -> (Bound<usize>, Bound<usize>) {
            (Bound::Unbounded, Bound::Unbounded)
        }
    }
    impl BufferBoundsOf<Point> for RangeFull {
        fn bounds_of(self, context: Size) -> (Bound<Point>, Bound<Point>) {
            (Bound::Unbounded, Bound::Unbounded)
        }
    }
    impl BufferBoundsOf<PointLike> for RangeFull {
        fn bounds_of(self, context: Size) -> (Bound<PointLike>, Bound<PointLike>) {
            (Bound::Unbounded, Bound::Unbounded)
        }
    }
    impl BufferBoundsOf<u16> for RangeFull {
        fn bounds_of(self, context: Size) -> (Bound<u16>, Bound<u16>) {
            (Bound::Unbounded, Bound::Unbounded)
        }
    }
}
mod index {
    use super::*;

    mod sealed {
        use super::*;

        pub trait Sealed {}
        impl Sealed for usize {}
        impl Sealed for u16 {}
        impl Sealed for i32 {}
        
        impl Sealed for Point {}
        impl Sealed for PointLike {}
    }
    pub trait BufferIndexOf<T>: Clone + sealed::Sealed {
        fn index_of(self, context: Size) -> T;
    }

    // usize
    impl BufferIndexOf<usize> for usize {
        fn index_of(self, context: Size) -> usize {
            self
        }
    }

    impl BufferIndexOf<Point> for usize {
        fn index_of(self, context: Size) -> Point {
            Point::new(self as u16 % context.width, self as u16 / context.width)
        }
    }

    impl BufferIndexOf<PointLike> for usize {
        fn index_of(self, context: Size) -> PointLike {
            (self as u16 % context.width, self as u16 / context.width)
        }
    }

    impl BufferIndexOf<u16> for usize {
        fn index_of(self, context: Size) -> u16 {
            self as u16
        }
    }
    
    // i32
    impl BufferIndexOf<usize> for i32 {
        fn index_of(self, context: Size) -> usize {
            self as usize
        }
    }

    impl BufferIndexOf<Point> for i32 {
        fn index_of(self, context: Size) -> Point {
            Point::new(self as u16 % context.width, self as u16 / context.width)
        }
    }

    impl BufferIndexOf<PointLike> for i32 {
        fn index_of(self, context: Size) -> PointLike {
            (self as u16 % context.width, self as u16 / context.width)
        }
    }

    impl BufferIndexOf<u16> for i32 {
        fn index_of(self, context: Size) -> u16 {
            self as u16
        }
    }

    // u16
    impl BufferIndexOf<usize> for u16 {
        fn index_of(self, context: Size) -> usize {
            self as usize
        }
    }

    impl BufferIndexOf<Point> for u16 {
        fn index_of(self, context: Size) -> Point {
            Point::new(self % context.width, self / context.width)
        }
    }

    impl BufferIndexOf<PointLike> for u16 {
        fn index_of(self, context: Size) -> PointLike {
            (self % context.width, self / context.width)
        }
    }

    impl BufferIndexOf<u16> for u16 {
        fn index_of(self, context: Size) -> u16 {
            self
        }
    }

    // Point
    impl BufferIndexOf<usize> for Point {
        fn index_of(self, context: Size) -> usize {
            (self.y as usize * context.width as usize + self.x as usize)
        }
    }

    impl BufferIndexOf<Point> for Point {
        fn index_of(self, context: Size) -> Point {
            self
        }
    }

    impl BufferIndexOf<PointLike> for Point {
        fn index_of(self, context: Size) -> PointLike {
            PointLike::from(self)
        }
    }

    impl BufferIndexOf<u16> for Point {
        fn index_of(self, context: Size) -> u16 {
            (self.y * context.width + self.x)
        }
    }

    // PointLike
    impl BufferIndexOf<Point> for PointLike {
        fn index_of(self, context: Size) -> Point {
            Point::from(self)
        }
    }

    impl BufferIndexOf<usize> for PointLike {
        fn index_of(self, context: Size) -> usize {
            (self.1 as usize * context.width as usize + self.0 as usize)
        }
    }

    impl BufferIndexOf<PointLike> for PointLike {
        fn index_of(self, context: Size) -> PointLike {
            self
        }
    }

    impl BufferIndexOf<u16> for PointLike {
        fn index_of(self, context: Size) -> u16 {
            (self.1 * context.width + self.0)
        }
    }
}
mod within {
    use super::*;
    pub trait BufferWithin {
        fn is_within(&self, context: Size) -> bool;
    }

    impl<T: BufferIndexOf<usize>> BufferWithin for T {
        fn is_within(&self, context: Size) -> bool {
            self.clone().index_of(context) < context.area()
        }
    }

    impl BufferWithin for Row {
        fn is_within(&self, context: Size) -> bool {
            self.into_inner() < context.height
        }
    }

    impl<T: BufferIndexOf<usize>> BufferWithin for Range<T> {
        fn is_within(&self, context: Size) -> bool {
            is_within(BufferBoundsOf::bounds_of(self.clone(), context), context)
        }
    }

    impl<T: BufferIndexOf<usize>> BufferWithin for RangeInclusive<T> {
        fn is_within(&self, context: Size) -> bool {
            is_within(BufferBoundsOf::bounds_of(self.clone(), context), context)
        }
    }

    impl<T: BufferIndexOf<usize>> BufferWithin for RangeTo<T> {
        fn is_within(&self, context: Size) -> bool {
            self.end.clone().index_of(context) < context.area()
        }
    }

    impl<T: BufferIndexOf<usize>> BufferWithin for RangeToInclusive<T> {
        fn is_within(&self, context: Size) -> bool {
            self.end.clone().index_of(context) + 1 < context.area()
        }
    }

    impl<T: BufferIndexOf<usize>> BufferWithin for RangeFrom<T> {
        fn is_within(&self, context: Size) -> bool {
            self.start.clone().index_of(context) < context.area()
        }
    }

    impl BufferWithin for RangeFull {
        fn is_within(&self, context: Size) -> bool {
            true
        }
    }

    #[inline]
    fn is_within(range: impl RangeBounds<usize>, context: Size) -> bool {
        let len = context.area();

        (match range.start_bound() {
            Bound::Unbounded => true,
            Bound::Included(&x) => x <= len,
            Bound::Excluded(&x) => x < len,
        }) && (match range.end_bound() {
            Bound::Unbounded => true,
            Bound::Included(&x) => x < len,
            Bound::Excluded(&x) => x <= len,
        })
    }
}
pub use bounds::BufferBoundsOf;
use index::BufferIndexOf;
pub use range::BufferRangeOf;
pub use slice_index::BufferSliceIndex;
pub use within::BufferWithin;

pub trait BufferIndex:
    BufferSliceIndex<Output = Cell>
    + BufferIndexOf<usize>
    + BufferIndexOf<Point>
    + BufferIndexOf<PointLike>
    + BufferIndexOf<u16>
{
    fn into_index<T>(self, context: &Buffer) -> T
    where
        Self: BufferIndexOf<T>,
    {
        BufferIndexOf::index_of(self, context.size())
    }
}
impl BufferIndex for usize {}
impl BufferIndex for i32 {}

impl BufferIndex for Point {}
impl BufferIndex for PointLike {}

pub trait BufferRange: BufferSliceIndex<Output = [Cell]> {}
impl<T: BufferIndexOf<usize>> BufferRange for Range<T> {}
impl<T: BufferIndexOf<usize>> BufferRange for RangeInclusive<T> {}
impl<T: BufferIndexOf<usize>> BufferRange for RangeTo<T> {}
impl<T: BufferIndexOf<usize>> BufferRange for RangeToInclusive<T> {}
impl<T: BufferIndexOf<usize>> BufferRange for RangeFrom<T> {}
impl BufferRange for RangeFull {}

impl<I: BufferSliceIndex> Index<I> for Buffer {
    type Output = I::Output;
    fn index(&self, index: I) -> &Self::Output {
        let index = index.into_slice_index(self);
        Index::index(&self.inner, index)
    }
}

impl<I: BufferSliceIndex> IndexMut<I> for Buffer {
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        let index = index.into_slice_index(self);
        IndexMut::index_mut(&mut self.inner, index)
    }
}
