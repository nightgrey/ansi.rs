use std::marker::Destruct;
use number::Number;
use crate::{Bounds, Point, Rect, Size};

/// Trait for component-wise comparable types.
pub const trait Compare<T> {
    /// Returns the smaller value, component-wise.
    fn min_component(self, other: Self) -> Self;
    /// Returns the larger value, component-wise.
    fn max_component(self, other: Self) -> Self;
    /// Returns the value clamped to the given range, component-wise.
    ///
    /// Shortcut for `self.max(min).min(max)`.
    fn clamp(self, min: Self, max: Self) -> Self where Self: Sized {
        self.max_component(min).min_component(max)
    }
}

const impl<T: [const] Ord + [const] Destruct> Compare<T> for Point<T> {
    fn min_component(self, other: Self) -> Self {
        Point {
            x: Ord::min(self.x, other.x),
            y: Ord::min(self.y, other.y),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Point {
            x: Ord::max(self.x, other.x),
            y: Ord::max(self.y, other.y),
        }
    }
}

const impl<T: [const] Ord + [const] Destruct> Compare<T> for Size<T> {
    fn min_component(self, other: Self) -> Self {
        Size {
            width: Ord::min(self.width, other.width),
            height: Ord::min(self.height, other.height),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Size {
            width: Ord::max(self.width, other.width),
            height: Ord::max(self.height, other.height),
        }
    }
}

const impl<T: [const] Ord + [const] Destruct> Compare<T> for Rect<T> {
    fn min_component(self, other: Self) -> Self {
        Rect {
            min: Compare::min_component(self.min, other.min),
            max: Compare::min_component(self.max, other.max),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Rect {
            min: Compare::max_component(self.min, other.min),
            max: Compare::max_component(self.max, other.max),
        }
    }
}

const impl<T: [const] Ord + [const] Destruct> Compare<T> for Bounds<T> {
    fn min_component(self, other: Self) -> Self {
        Bounds {
            origin: Compare::min_component(self.origin, other.origin),
            size: Compare::min_component(self.size, other.size),
        }
    }
    fn max_component(self, other: Self) -> Self {
        Bounds {
            origin: Compare::max_component(self.origin, other.origin),
            size: Compare::max_component(self.size, other.size),
        }
    }
}