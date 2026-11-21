use crate::{Buffer, Cell};
use geometry::{Bounded, Point, PointLike, Row, Size};
use std::ops::*;
use std::slice::SliceIndex;

pub trait BufferIndex: BufferRangeBounds<usize> + Clone {
    type Output: ?Sized;
    type SliceIndex: SliceIndex<[Cell], Output = <Self as BufferIndex>::Output>;

    fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex;
}

pub trait BufferPosition<T>: Clone {
    fn into_index(self, context: Size) -> T;
}

pub trait BufferRangeBounds<T>: Clone {
    type RangeBounds: RangeBounds<T>;
    fn into_range(self, context: Size) -> Self::RangeBounds;
    fn start(&self, context: Size) -> Bound<T>;
    fn end(&self, context: Size) -> Bound<T>;
    fn len(&self, context: Size) -> usize;
}

pub trait BufferIndexWithin {
    fn is_within(&self, context: Size) -> bool;
}
impl BufferIndex for usize {
    type Output = Cell;
    type SliceIndex = usize;

    fn into_slice_index(self, context: &Buffer) -> Self::SliceIndex {
        self
    }
}

impl BufferIndex for u16 {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        self as usize
    }
}
impl BufferIndex for Point {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        self.into_index(context.size())
    }
}

impl BufferIndex for PointLike<u16> {
    type Output = Cell;
    type SliceIndex = usize;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> usize {
        self.into_index(context.size())
    }
}

impl BufferIndex for Row {
    type Output = [Cell];
    type SliceIndex = Range<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> Range<usize> {
        self.into_index(context.size())
    }
}

impl<T: BufferPosition<usize>> BufferIndex for Range<T> {
    type Output = [Cell];
    type SliceIndex = Range<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> Range<usize> {
        self.into_index(context.size())
    }
}

impl<T: BufferPosition<usize>> BufferIndex for RangeInclusive<T> {
    type Output = [Cell];
    type SliceIndex = RangeInclusive<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> RangeInclusive<usize> {
        self.into_index(context.size())
    }
}

impl<T: BufferPosition<usize>> BufferIndex for RangeTo<T> {
    type Output = [Cell];
    type SliceIndex = RangeTo<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> RangeTo<usize> {
        self.into_index(context.size())
    }
}

impl<T: BufferPosition<usize>> BufferIndex for RangeToInclusive<T> {
    type Output = [Cell];
    type SliceIndex = RangeToInclusive<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> RangeToInclusive<usize> {
        self.into_index(context.size())
    }
}
impl<T: BufferPosition<usize>> BufferIndex for RangeFrom<T> {
    type Output = [Cell];
    type SliceIndex = RangeFrom<usize>;

    #[inline]
    fn into_slice_index(self, context: &Buffer) -> RangeFrom<usize> {
        self.into_index(context.size())
    }
}

impl BufferIndex for RangeFull {
    type Output = [Cell];
    type SliceIndex = RangeFull;

    #[inline]
    fn into_slice_index(self, _: &Buffer) -> RangeFull {
        ..
    }
}

// usize
impl BufferPosition<usize> for usize {
    fn into_index(self, context: Size) -> usize {
        self
    }
}

impl BufferPosition<Point> for usize {
    fn into_index(self, context: Size) -> Point {
        Point::new(self as u16 % context.width, self as u16 / context.width)
    }
}

impl BufferPosition<PointLike> for usize {
    fn into_index(self, context: Size) -> PointLike {
        (self as u16 % context.width, self as u16 / context.width)
    }
}

impl BufferRangeBounds<usize> for usize {
    type RangeBounds = (Bound<usize>, Bound<usize>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        (Bound::Included(self), Bound::Included(self))
    }

    fn start(&self, context: Size) -> Bound<usize> {
        Bound::Included(*self)
    }

    fn end(&self, context: Size) -> Bound<usize> {
        Bound::Included(*self)
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<Point> for usize {
    type RangeBounds = (Bound<Point>, Bound<Point>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: Point = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<Point> {
        Bound::Included(self.into_index(context))
    }

    fn end(&self, context: Size) -> Bound<Point> {
        Bound::Included(self.into_index(context))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<PointLike> for usize {
    type RangeBounds = (Bound<PointLike>, Bound<PointLike>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: PointLike = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(self.into_index(context))
    }

    fn end(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(self.into_index(context))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

// u16
impl BufferPosition<usize> for u16 {
    fn into_index(self, context: Size) -> usize {
        self as usize
    }
}

impl BufferPosition<Point> for u16 {
    fn into_index(self, context: Size) -> Point {
        Point::new(self % context.width, self / context.width)
    }
}

impl BufferPosition<PointLike> for u16 {
    fn into_index(self, context: Size) -> PointLike {
        (self % context.width, self / context.width)
    }
}

impl BufferRangeBounds<usize> for u16 {
    type RangeBounds = (Bound<usize>, Bound<usize>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        (
            Bound::Included(self as usize),
            Bound::Included(self as usize),
        )
    }

    fn start(&self, _context: Size) -> Bound<usize> {
        Bound::Included(*self as usize)
    }

    fn end(&self, _context: Size) -> Bound<usize> {
        Bound::Included(*self as usize)
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<Point> for u16 {
    type RangeBounds = (Bound<Point>, Bound<Point>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: Point = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<Point> {
        Bound::Included(BufferPosition::<Point>::into_index(*self, context))
    }

    fn end(&self, context: Size) -> Bound<Point> {
        Bound::Included(BufferPosition::<Point>::into_index(*self, context))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<PointLike> for u16 {
    type RangeBounds = (Bound<PointLike>, Bound<PointLike>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: PointLike = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(BufferPosition::<PointLike>::into_index(*self, context))
    }

    fn end(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(BufferPosition::<PointLike>::into_index(*self, context))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

// Point
impl BufferPosition<usize> for Point {
    fn into_index(self, context: Size) -> usize {
        (self.y * context.width + self.x) as usize
    }
}

impl BufferPosition<Point> for Point {
    fn into_index(self, context: Size) -> Point {
        self
    }
}

impl BufferPosition<PointLike> for Point {
    fn into_index(self, context: Size) -> PointLike {
        PointLike::from(self)
    }
}

impl BufferRangeBounds<usize> for Point {
    type RangeBounds = (Bound<usize>, Bound<usize>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: usize = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<usize> {
        Bound::Included(BufferPosition::<usize>::into_index(self.clone(), context))
    }

    fn end(&self, context: Size) -> Bound<usize> {
        Bound::Included(BufferPosition::<usize>::into_index(self.clone(), context))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<Point> for Point {
    type RangeBounds = (Bound<Point>, Bound<Point>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index = self;
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, _context: Size) -> Bound<Point> {
        Bound::Included(self.clone())
    }

    fn end(&self, _context: Size) -> Bound<Point> {
        Bound::Included(self.clone())
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<PointLike> for Point {
    type RangeBounds = (Bound<PointLike>, Bound<PointLike>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: PointLike = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(BufferPosition::<PointLike>::into_index(
            self.clone(),
            context,
        ))
    }

    fn end(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(BufferPosition::<PointLike>::into_index(
            self.clone(),
            context,
        ))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

// PointLike
impl BufferPosition<Point> for PointLike {
    fn into_index(self, context: Size) -> Point {
        Point::from(self)
    }
}

impl BufferPosition<usize> for PointLike {
    fn into_index(self, context: Size) -> usize {
        (self.1 * context.width + self.0) as usize
    }
}

impl BufferPosition<PointLike> for PointLike {
    fn into_index(self, context: Size) -> PointLike {
        self
    }
}

impl BufferRangeBounds<usize> for PointLike {
    type RangeBounds = (Bound<usize>, Bound<usize>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: usize = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<usize> {
        Bound::Included(BufferPosition::<usize>::into_index(self.clone(), context))
    }

    fn end(&self, context: Size) -> Bound<usize> {
        Bound::Included(BufferPosition::<usize>::into_index(self.clone(), context))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<Point> for PointLike {
    type RangeBounds = (Bound<Point>, Bound<Point>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: Point = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<Point> {
        Bound::Included(BufferPosition::<Point>::into_index(self.clone(), context))
    }

    fn end(&self, context: Size) -> Bound<Point> {
        Bound::Included(BufferPosition::<Point>::into_index(self.clone(), context))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

impl BufferRangeBounds<PointLike> for PointLike {
    type RangeBounds = (Bound<PointLike>, Bound<PointLike>);

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let index: PointLike = self.into_index(context);
        (Bound::Included(index), Bound::Included(index))
    }

    fn start(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(BufferPosition::<PointLike>::into_index(
            self.clone(),
            context,
        ))
    }

    fn end(&self, context: Size) -> Bound<PointLike> {
        Bound::Included(BufferPosition::<PointLike>::into_index(
            self.clone(),
            context,
        ))
    }

    fn len(&self, context: Size) -> usize {
        1
    }
}

// Row
impl BufferPosition<Range<usize>> for Row {
    fn into_index(self, context: Size) -> Range<usize> {
        let width = (context.width) as usize;
        let start = (self.into_inner() as usize * width);
        start..start + width
    }
}

impl BufferRangeBounds<usize> for Row {
    type RangeBounds = Range<usize>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let width = (context.width) as usize;
        let start = (self.into_inner() as usize * width);
        BufferPosition::<usize>::into_index(start, context)
            ..BufferPosition::<usize>::into_index(start + width, context)
    }

    fn start(&self, context: Size) -> Bound<usize> {
        let width = context.width as usize;
        let start = self.clone().into_inner() as usize * width;
        Bound::Included(start)
    }

    fn end(&self, context: Size) -> Bound<usize> {
        let width = context.width as usize;
        let start = self.clone().into_inner() as usize * width;
        Bound::Excluded(start + width)
    }

    fn len(&self, context: Size) -> usize {
        context.width as usize
    }
}

impl BufferRangeBounds<Point> for Row {
    type RangeBounds = Range<Point>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let width = (context.width) as usize;
        let start = (self.into_inner() as usize * width);
        BufferPosition::<Point>::into_index(start, context)
            ..BufferPosition::<Point>::into_index(start + width, context)
    }

    fn start(&self, context: Size) -> Bound<Point> {
        let width = context.width as usize;
        let start = self.clone().into_inner() as usize * width;
        Bound::Included(BufferPosition::<Point>::into_index(start, context))
    }

    fn end(&self, context: Size) -> Bound<Point> {
        let width = context.width as usize;
        let start = self.clone().into_inner() as usize * width;
        Bound::Excluded(BufferPosition::<Point>::into_index(start + width, context))
    }

    fn len(&self, context: Size) -> usize {
        context.width as usize
    }
}

impl BufferRangeBounds<PointLike> for Row {
    type RangeBounds = Range<PointLike>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        let width = (context.width) as usize;
        let start = (self.into_inner() as usize * width);
        BufferPosition::<PointLike>::into_index(start, context)
            ..BufferPosition::<PointLike>::into_index(start + width, context)
    }

    fn start(&self, context: Size) -> Bound<PointLike> {
        let width = context.width as usize;
        let start = self.clone().into_inner() as usize * width;
        Bound::Included(BufferPosition::<PointLike>::into_index(start, context))
    }

    fn end(&self, context: Size) -> Bound<PointLike> {
        let width = context.width as usize;
        let start = self.clone().into_inner() as usize * width;
        Bound::Excluded(BufferPosition::<PointLike>::into_index(
            start + width,
            context,
        ))
    }

    fn len(&self, context: Size) -> usize {
        context.width as usize
    }
}

// Range
impl<T: BufferPosition<usize>> BufferPosition<Range<usize>> for Range<T> {
    fn into_index(self, context: Size) -> Range<usize> {
        let start = self.start.into_index(context);
        let end = self.end.into_index(context);
        start..end
    }
}

impl<T: BufferPosition<usize>> BufferRangeBounds<usize> for Range<T> {
    type RangeBounds = Range<usize>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        self.into_index(context)
    }

    fn start(&self, context: Size) -> Bound<usize> {
        Bound::Included(self.start.clone().into_index(context))
    }

    fn end(&self, context: Size) -> Bound<usize> {
        Bound::Excluded(self.end.clone().into_index(context))
    }

    fn len(&self, context: Size) -> usize {
        ExactSizeIterator::len(&self.clone().into_range(context))
    }
}

impl<T: BufferPosition<usize>> BufferPosition<RangeInclusive<usize>> for RangeInclusive<T> {
    fn into_index(self, context: Size) -> RangeInclusive<usize> {
        let start = self.start().clone().into_index(context);
        let end = self.end().clone().into_index(context);
        start..=end
    }
}

impl<T: BufferPosition<usize>> BufferRangeBounds<usize> for RangeInclusive<T> {
    type RangeBounds = RangeInclusive<usize>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        self.into_index(context)
    }

    fn start(&self, context: Size) -> Bound<usize> {
        Bound::Included(self.start().clone().into_index(context))
    }

    fn end(&self, context: Size) -> Bound<usize> {
        Bound::Included(self.end().clone().into_index(context))
    }

    fn len(&self, context: Size) -> usize {
        match BufferRangeBounds::end(self, context) {
            Bound::Included(end) => end,
            Bound::Excluded(end) => end + 1,
            Bound::Unbounded => context.area(),
        }
    }
}

impl<T: BufferPosition<usize>> BufferPosition<RangeTo<usize>> for RangeTo<T> {
    fn into_index(self, context: Size) -> RangeTo<usize> {
        let end = self.end.into_index(context);
        ..end
    }
}

impl<T: BufferPosition<usize>> BufferRangeBounds<usize> for RangeTo<T> {
    type RangeBounds = RangeTo<usize>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        self.into_index(context)
    }

    fn start(&self, _context: Size) -> Bound<usize> {
        Bound::Unbounded
    }

    fn end(&self, context: Size) -> Bound<usize> {
        Bound::Excluded(self.end.clone().into_index(context))
    }

    fn len(&self, context: Size) -> usize {
        match self.end(context) {
            Bound::Included(end) => end,
            Bound::Excluded(end) => end + 1,
            Bound::Unbounded => context.area(),
        }
    }
}

impl<T: BufferPosition<usize>> BufferPosition<RangeToInclusive<usize>> for RangeToInclusive<T> {
    fn into_index(self, context: Size) -> RangeToInclusive<usize> {
        let end = self.end.into_index(context);
        ..=end
    }
}

impl<T: BufferPosition<usize>> BufferRangeBounds<usize> for RangeToInclusive<T> {
    type RangeBounds = RangeToInclusive<usize>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        self.into_index(context)
    }

    fn start(&self, _context: Size) -> Bound<usize> {
        Bound::Unbounded
    }

    fn end(&self, context: Size) -> Bound<usize> {
        Bound::Included(self.end.clone().into_index(context))
    }

    fn len(&self, context: Size) -> usize {
        match BufferRangeBounds::end(self, context) {
            Bound::Included(end) => end,
            Bound::Excluded(end) => end + 1,
            Bound::Unbounded => context.area(),
        }
    }
}

impl<T: BufferPosition<usize>> BufferPosition<RangeFrom<usize>> for RangeFrom<T> {
    fn into_index(self, context: Size) -> RangeFrom<usize> {
        let start = self.start.into_index(context);
        start..
    }
}

impl<T: BufferPosition<usize>> BufferRangeBounds<usize> for RangeFrom<T> {
    type RangeBounds = RangeFrom<usize>;

    fn into_range(self, context: Size) -> Self::RangeBounds {
        self.into_index(context)
    }

    fn start(&self, context: Size) -> Bound<usize> {
        Bound::Included(self.start.clone().into_index(context))
    }

    fn end(&self, _context: Size) -> Bound<usize> {
        Bound::Unbounded
    }

    fn len(&self, context: Size) -> usize {
        match BufferRangeBounds::end(self, context) {
            Bound::Included(end) => end,
            Bound::Excluded(end) => end + 1,
            Bound::Unbounded => context.area(),
        }
    }
}

impl BufferPosition<RangeFull> for RangeFull {
    fn into_index(self, context: Size) -> RangeFull {
        ..
    }
}

impl BufferRangeBounds<usize> for RangeFull {
    type RangeBounds = Self;

    fn into_range(self, _context: Size) -> Self::RangeBounds {
        ..
    }

    fn start(&self, _context: Size) -> Bound<usize> {
        Bound::Unbounded
    }

    fn end(&self, _context: Size) -> Bound<usize> {
        Bound::Unbounded
    }

    fn len(&self, context: Size) -> usize {
        context.area()
    }
}

impl BufferIndexWithin for u16 {
    fn is_within(&self, context: Size) -> bool {
        (*self as usize) < context.area()
    }
}

impl BufferIndexWithin for usize {
    fn is_within(&self, context: Size) -> bool {
        *self < context.area()
    }
}

impl BufferIndexWithin for Point {
    fn is_within(&self, context: Size) -> bool {
        let idx: usize = self.into_index(context);
        idx < context.area()
    }
}

impl BufferIndexWithin for PointLike {
    fn is_within(&self, context: Size) -> bool {
        let idx: usize = self.into_index(context);
        idx < context.area()
    }
}

impl BufferIndexWithin for Row {
    fn is_within(&self, context: Size) -> bool {
        self.into_inner() < context.height
    }
}

impl<T: BufferPosition<usize>> BufferIndexWithin for Range<T> {
    fn is_within(&self, context: Size) -> bool {
        is_within(self.clone().into_range(context), context)
    }
}

impl<T: BufferPosition<usize>> BufferIndexWithin for RangeInclusive<T> {
    fn is_within(&self, context: Size) -> bool {
        is_within(self.clone().into_range(context), context)
    }
}

impl<T: BufferPosition<usize>> BufferIndexWithin for RangeTo<T> {
    fn is_within(&self, context: Size) -> bool {
        is_within(self.clone().into_range(context), context)
    }
}

impl<T: BufferPosition<usize>> BufferIndexWithin for RangeToInclusive<T> {
    fn is_within(&self, context: Size) -> bool {
        is_within(self.clone().into_range(context), context)
    }
}

impl<T: BufferPosition<usize>> BufferIndexWithin for RangeFrom<T> {
    fn is_within(&self, context: Size) -> bool {
        is_within(self.clone().into_range(context), context)
    }
}

impl BufferIndexWithin for RangeFull {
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
