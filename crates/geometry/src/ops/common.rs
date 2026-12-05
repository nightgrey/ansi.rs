use crate::{Bounds, Edges, Line, Point, Rect, Size};
use number::{SaturatingAdd, SaturatingSub};
use std::marker::Destruct;
use std::ops::{Add, AddAssign, Sub, SubAssign};

// Bounds + Point — a pure translation: the size is untouched, mirroring
// `Translate`/`SaturatingTranslateSigned`, which delegate here.
const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Point<T>> for Bounds<T> {
    type Output = Self;

    fn add(self, rhs: Point<T>) -> Self::Output {
        Self {
            origin: self.origin + rhs,
            size: self.size,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Point<T>> for Bounds<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Point<T>) {
        self.origin += rhs;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Point<T>> for Bounds<T> {
    type Output = Self;

    fn sub(self, rhs: Point<T>) -> Self {
        Self {
            origin: self.origin - rhs,
            size: self.size,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<Point<T>> for Bounds<T> {
    fn sub_assign(&mut self, rhs: Point<T>) {
        self.origin -= rhs;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy>
    SaturatingAdd<Point<T>> for Bounds<T>
{
    fn saturating_add(self, rhs: Point<T>) -> Self {
        Self {
            origin: self.origin.saturating_add(rhs),
            size: self.size,
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy>
    SaturatingSub<Point<T>> for Bounds<T>
{
    fn saturating_sub(self, rhs: Point<T>) -> Self {
        Self {
            origin: self.origin.saturating_sub(rhs),
            size: self.size,
        }
    }
}

// Bounds + Edges

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy>
    Add<Edges<T>> for Bounds<T>
{
    type Output = Self;

    fn add(self, rhs: Edges<T>) -> Self::Output {
        let origin_x = self.origin.x - rhs.left;
        let origin_y = self.origin.y - rhs.top;
        let size_w = self.size.width + rhs.right;
        let size_h = self.size.height + rhs.bottom;

        Bounds {
            origin: Point {
                x: origin_x,
                y: origin_y,
            },
            size: Size {
                width: size_w,
                height: size_h,
            },
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy>
    Sub<Edges<T>> for Bounds<T>
{
    type Output = Self;

    fn sub(self, rhs: Edges<T>) -> Self {
        let origin_x = self.origin.x + rhs.left;
        let origin_y = self.origin.y + rhs.top;
        let size_w = self.size.width - rhs.right;
        let size_h = self.size.height - rhs.bottom;

        Bounds {
            origin: Point {
                x: origin_x,
                y: origin_y,
            },
            size: Size {
                width: size_w,
                height: size_h,
            },
        }
    }
}

const impl<
    T: [const] SaturatingAdd<T, Output = T>
        + [const] SaturatingSub<T, Output = T>
        + [const] Destruct
        + Copy,
> SaturatingAdd<Edges<T>> for Bounds<T>
{
    fn saturating_add(self, rhs: Edges<T>) -> Self {
        let origin_x = self.origin.x.saturating_sub(rhs.left);
        let origin_y = self.origin.y.saturating_sub(rhs.top);
        let size_w = self.size.width.saturating_add(rhs.right);
        let size_h = self.size.height.saturating_add(rhs.bottom);

        Bounds {
            origin: Point {
                x: origin_x,
                y: origin_y,
            },
            size: Size {
                width: size_w,
                height: size_h,
            },
        }
    }
}

const impl<
    T: [const] SaturatingAdd<T, Output = T>
        + [const] SaturatingSub<T, Output = T>
        + [const] Destruct
        + Copy,
> SaturatingSub<Edges<T>> for Bounds<T>
{
    fn saturating_sub(self, other: Edges<T>) -> Self {
        let origin_x = self.origin.x.saturating_add(other.left);
        let origin_y = self.origin.y.saturating_add(other.top);
        let size_w = self.size.width.saturating_sub(other.right);
        let size_h = self.size.height.saturating_sub(other.bottom);

        Bounds {
            origin: Point {
                x: origin_x,
                y: origin_y,
            },
            size: Size {
                width: size_w,
                height: size_h,
            },
        }
    }
}

// Rect + Point

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Point<T>> for Rect<T> {
    type Output = Self;

    fn add(self, rhs: Point<T>) -> Self::Output {
        Self {
            min: self.min + rhs,
            max: self.max + rhs,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Point<T>> for Rect<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Point<T>) {
        self.min += rhs;
        self.max += rhs;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Point<T>> for Rect<T> {
    type Output = Self;

    fn sub(self, rhs: Point<T>) -> Self {
        Self {
            min: self.min - rhs,
            max: self.max - rhs,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<Point<T>> for Rect<T> {
    fn sub_assign(&mut self, rhs: Point<T>) {
        self.min -= rhs;
        self.max -= rhs;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy>
    SaturatingAdd<Point<T>> for Rect<T>
{
    fn saturating_add(self, rhs: Point<T>) -> Self {
        Self {
            min: self.min.saturating_add(rhs),
            max: self.max.saturating_add(rhs),
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy>
    SaturatingSub<Point<T>> for Rect<T>
{
    fn saturating_sub(self, rhs: Point<T>) -> Self {
        Self {
            min: self.min.saturating_sub(rhs),
            max: self.max.saturating_sub(rhs),
        }
    }
}

// Rect + Edges

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy>
    Add<Edges<T>> for Rect<T>
{
    type Output = Self;

    fn add(self, rhs: Edges<T>) -> Self::Output {
        let min_x = self.min.x - rhs.left;
        let min_y = self.min.y - rhs.top;
        let max_x = self.max.x + rhs.right;
        let max_y = self.max.y + rhs.bottom;

        Rect {
            min: Point { x: min_x, y: min_y },
            max: Point { x: max_x, y: max_y },
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy>
    Sub<Edges<T>> for Rect<T>
{
    type Output = Self;

    fn sub(self, rhs: Edges<T>) -> Self {
        let min_x = self.min.x + rhs.left;
        let min_y = self.min.y + rhs.top;
        let max_x = self.max.x - rhs.right;
        let max_y = self.max.y - rhs.bottom;

        Rect {
            min: Point { x: min_x, y: min_y },
            max: Point { x: max_x, y: max_y },
        }
    }
}

const impl<
    T: [const] SaturatingAdd<T, Output = T>
        + [const] SaturatingSub<T, Output = T>
        + [const] Destruct
        + Copy,
> SaturatingAdd<Edges<T>> for Rect<T>
{
    fn saturating_add(self, other: Edges<T>) -> Self {
        let min_x = self.min.x.saturating_sub(other.left);
        let min_y = self.min.y.saturating_sub(other.top);
        let max_x = self.max.x.saturating_add(other.right);
        let max_y = self.max.y.saturating_add(other.bottom);

        Rect {
            min: Point { x: min_x, y: min_y },
            max: Point { x: max_x, y: max_y },
        }
    }
}

const impl<
    T: [const] SaturatingAdd<T, Output = T>
        + [const] SaturatingSub<T, Output = T>
        + [const] Destruct
        + Copy,
> SaturatingSub<Edges<T>> for Rect<T>
{
    fn saturating_sub(self, other: Edges<T>) -> Self {
        let min_x = self.min.x.saturating_add(other.left);
        let min_y = self.min.y.saturating_add(other.top);
        let max_x = self.max.x.saturating_sub(other.right);
        let max_y = self.max.y.saturating_sub(other.bottom);

        Rect {
            min: Point { x: min_x, y: min_y },
            max: Point { x: max_x, y: max_y },
        }
    }
}

// Size + Point

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Point<T>> for Size<T> {
    type Output = Self;

    fn add(self, rhs: Point<T>) -> Self::Output {
        Self {
            width: self.width + rhs.x,
            height: self.height + rhs.y,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Point<T>> for Size<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Point<T>) {
        self.width += rhs.x;
        self.height += rhs.y;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Point<T>> for Size<T> {
    type Output = Self;

    fn sub(self, rhs: Point<T>) -> Self {
        Self {
            width: self.width - rhs.x,
            height: self.height - rhs.y,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<Point<T>> for Size<T> {
    fn sub_assign(&mut self, rhs: Point<T>) {
        self.width -= rhs.x;
        self.height -= rhs.y;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy>
    SaturatingAdd<Point<T>> for Size<T>
{
    fn saturating_add(self, rhs: Point<T>) -> Self {
        Self {
            width: self.width.saturating_add(rhs.x),
            height: self.height.saturating_add(rhs.y),
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy>
    SaturatingSub<Point<T>> for Size<T>
{
    fn saturating_sub(self, rhs: Point<T>) -> Self {
        Self {
            width: self.width.saturating_sub(rhs.x),
            height: self.height.saturating_sub(rhs.y),
        }
    }
}

// Size + T

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<T> for Size<T> {
    type Output = Self;

    fn add(self, rhs: T) -> Self::Output {
        Self {
            width: self.width + rhs,
            height: self.height + rhs,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<T> for Size<T> {
    #[inline]
    fn add_assign(&mut self, rhs: T) {
        self.width += rhs;
        self.height += rhs;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<T> for Size<T> {
    type Output = Self;

    fn sub(self, rhs: T) -> Self {
        Self {
            width: self.width - rhs,
            height: self.height - rhs,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<T> for Size<T> {
    fn sub_assign(&mut self, rhs: T) {
        self.width -= rhs;
        self.height -= rhs;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy> SaturatingAdd<T>
    for Size<T>
{
    fn saturating_add(self, rhs: T) -> Self {
        Self {
            width: self.width.saturating_add(rhs),
            height: self.height.saturating_add(rhs),
        }
    }
}
const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy> SaturatingSub<T>
    for Size<T>
{
    fn saturating_sub(self, rhs: T) -> Self {
        Self {
            width: self.width.saturating_sub(rhs),
            height: self.height.saturating_sub(rhs),
        }
    }
}

// Size + Edges

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Edges<T>> for Size<T> {
    type Output = Self;

    fn add(self, rhs: Edges<T>) -> Self::Output {
        let width = self.width + rhs.left + rhs.right;
        let height = self.height + rhs.top + rhs.bottom;

        Size { width, height }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Edges<T>> for Size<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Edges<T>) {
        self.width.add_assign(rhs.left);
        self.width.add_assign(rhs.right);
        self.height.add_assign(rhs.top);
        self.height.add_assign(rhs.bottom);
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Edges<T>> for Size<T> {
    type Output = Self;

    fn sub(self, rhs: Edges<T>) -> Self {
        Size {
            width: self.width.sub(rhs.left).sub(rhs.right),
            height: self.height.sub(rhs.top).sub(rhs.bottom),
        }
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy>
    SaturatingAdd<Edges<T>> for Size<T>
{
    fn saturating_add(self, other: Edges<T>) -> Self {
        Size {
            width: self
                .width
                .saturating_add(other.left)
                .saturating_add(other.right),
            height: self
                .height
                .saturating_add(other.top)
                .saturating_add(other.bottom),
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy>
    SaturatingSub<Edges<T>> for Size<T>
{
    fn saturating_sub(self, other: Edges<T>) -> Self {
        Size {
            width: self
                .width
                .saturating_sub(other.left)
                .saturating_sub(other.right),
            height: self
                .height
                .saturating_sub(other.top)
                .saturating_sub(other.bottom),
        }
    }
}

// Line + Point

const impl<T: [const] Add<T, Output = T> + [const] Destruct + Copy> Add<Point<T>> for Line<T> {
    type Output = Self;

    fn add(self, rhs: Point<T>) -> Self::Output {
        Self {
            start: self.start + rhs,
            end: self.end + rhs,
        }
    }
}

const impl<T: [const] AddAssign<T> + [const] Destruct + Copy> AddAssign<Point<T>> for Line<T> {
    #[inline]
    fn add_assign(&mut self, rhs: Point<T>) {
        self.start += rhs;
        self.end += rhs;
    }
}

const impl<T: [const] Sub<T, Output = T> + [const] Destruct + Copy> Sub<Point<T>> for Line<T> {
    type Output = Self;

    fn sub(self, rhs: Point<T>) -> Self {
        Self {
            start: self.start - rhs,
            end: self.end - rhs,
        }
    }
}

const impl<T: [const] SubAssign<T> + [const] Destruct + Copy> SubAssign<Point<T>> for Line<T> {
    fn sub_assign(&mut self, rhs: Point<T>) {
        self.start -= rhs;
        self.end -= rhs;
    }
}

const impl<T: [const] SaturatingAdd<T, Output = T> + [const] Destruct + Copy>
    SaturatingAdd<Point<T>> for Line<T>
{
    fn saturating_add(self, rhs: Point<T>) -> Self {
        Self {
            start: self.start.saturating_add(rhs),
            end: self.end.saturating_add(rhs),
        }
    }
}

const impl<T: [const] SaturatingSub<T, Output = T> + [const] Destruct + Copy>
    SaturatingSub<Point<T>> for Line<T>
{
    fn saturating_sub(self, rhs: Point<T>) -> Self {
        Self {
            start: self.start.saturating_sub(rhs),
            end: self.end.saturating_sub(rhs),
        }
    }
}

// Line + Edges

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy>
    Add<Edges<T>> for Line<T>
{
    type Output = Self;

    fn add(self, rhs: Edges<T>) -> Self::Output {
        let start_x = self.start.x - rhs.left;
        let start_y = self.start.y - rhs.top;
        let end_x = self.end.x + rhs.right;
        let end_y = self.end.y + rhs.bottom;

        Line {
            start: Point {
                x: start_x,
                y: start_y,
            },
            end: Point { x: end_x, y: end_y },
        }
    }
}

const impl<T: [const] Add<T, Output = T> + [const] Sub<T, Output = T> + [const] Destruct + Copy>
    Sub<Edges<T>> for Line<T>
{
    type Output = Self;

    fn sub(self, rhs: Edges<T>) -> Self {
        let start_x = self.start.x + rhs.left;
        let start_y = self.start.y + rhs.top;
        let end_x = self.end.x - rhs.right;
        let end_y = self.end.y - rhs.bottom;

        Line {
            start: Point {
                x: start_x,
                y: start_y,
            },
            end: Point { x: end_x, y: end_y },
        }
    }
}

const impl<
    T: [const] SaturatingAdd<T, Output = T>
        + [const] SaturatingSub<T, Output = T>
        + [const] Destruct
        + Copy,
> SaturatingAdd<Edges<T>> for Line<T>
{
    fn saturating_add(self, other: Edges<T>) -> Self {
        let start_x = self.start.x.saturating_sub(other.left);
        let start_y = self.start.y.saturating_sub(other.top);
        let end_x = self.end.x.saturating_add(other.right);
        let end_y = self.end.y.saturating_add(other.bottom);

        Line {
            start: Point {
                x: start_x,
                y: start_y,
            },
            end: Point { x: end_x, y: end_y },
        }
    }
}

const impl<
    T: [const] SaturatingAdd<T, Output = T>
        + [const] SaturatingSub<T, Output = T>
        + [const] Destruct
        + Copy,
> SaturatingSub<Edges<T>> for Line<T>
{
    fn saturating_sub(self, other: Edges<T>) -> Self {
        let start_x = self.start.x.saturating_add(other.left);
        let start_y = self.start.y.saturating_add(other.top);
        let end_x = self.end.x.saturating_sub(other.right);
        let end_y = self.end.y.saturating_sub(other.bottom);

        Line {
            start: Point {
                x: start_x,
                y: start_y,
            },
            end: Point { x: end_x, y: end_y },
        }
    }
}
