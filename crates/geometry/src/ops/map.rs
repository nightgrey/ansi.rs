use std::marker::Destruct;
use crate::{Bounds, Edges, Point, Rect, Size};

pub const trait Map<T, U> {
    type Output;

    fn map<F>(self, f: F) -> Self::Output
    where
        F: [const] Fn(T) -> U + [const] Destruct,
        Self: [const] Destruct,
    ;
}

const impl<T, U> Map<Point<T>, Point<U>> for Rect<T> {
    type Output = Rect<U>;

    fn map<F>(self, f: F) -> Self::Output
    where
        F: [const] Fn(Point<T>) -> Point<U> + [const] Destruct,
        Self: [const] Destruct,
    {
        Rect {
            min: f(self.min),
            max: f(self.max),
        }
    }
}

const impl<T, U> Map<T, U> for Size<T> {
    type Output = Size<U>;

    fn map<F>(self, f: F) -> Self::Output
    where
        F: [const] Fn(T) -> U + [const] Destruct,
        Self: [const] Destruct,
    {
        Size {
            width: f(self.width),
            height: f(self.height),
        }
    }
}

const impl<T, U> Map<T, U> for Point<T> {
    type Output = Point<U>;

    fn map<F>(self, f: F) -> Self::Output
    where
        F: [const] Fn(T) -> U + [const] Destruct,
        Self: [const] Destruct,
    {
        Point {
            x: f(self.x),
            y: f(self.y),
        }
    }
}
const impl<T, U> Map<T, U> for Edges<T> {
    type Output = Edges<U>;

    fn map<F>(self, f: F) -> Self::Output
    where
        F: [const] Fn(T) -> U + [const] Destruct,
        Self: [const] Destruct,
    {
        Edges {
            top: f(self.top),
            right: f(self.right),
            bottom: f(self.bottom),
            left: f(self.left),
        }
    }
}
