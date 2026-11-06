use crate::{Bounds, Column, Edges, Line, Point, Rect, Row, Sides, Size};
use number::{Max, Min, Number, One, Zero};

const impl<T: [const] Zero> Zero for Point<T> {
    const ZERO: Self = Self {
        x: T::ZERO,
        y: T::ZERO,
    };
}
const impl<T: [const] One> One for Point<T> {
    const ONE: Self = Self {
        x: T::ONE,
        y: T::ONE,
    };
}
const impl<T: [const] Min> Min for Point<T> {
    const MIN: Self = Self {
        x: T::MIN,
        y: T::MIN,
    };
}
const impl<T: [const] Max> Max for Point<T> {
    const MAX: Self = Self {
        x: T::MAX,
        y: T::MAX,
    };
}

const impl<T: [const] Zero> Zero for Row<T> {
    const ZERO: Self = Self(T::ZERO);
}
const impl<T: [const] One> One for Row<T> {
    const ONE: Self = Self(T::ONE);
}
const impl<T: [const] Min> Min for Row<T> {
    const MIN: Self = Self(T::MIN);
}
const impl<T: [const] Max> Max for Row<T> {
    const MAX: Self = Self(T::MAX);
}

const impl<T: [const] Zero> Zero for Column<T> {
    const ZERO: Self = Self(T::ZERO);
}
const impl<T: [const] One> One for Column<T> {
    const ONE: Self = Self(T::ONE);
}
const impl<T: [const] Min> Min for Column<T> {
    const MIN: Self = Self(T::MIN);
}
const impl<T: [const] Max> Max for Column<T> {
    const MAX: Self = Self(T::MAX);
}

const impl<T: [const] Number> Zero for Rect<T> {
    const ZERO: Self = Self {
        min: Point::ZERO,
        max: Point::ZERO,
    };
}
const impl<T: [const] Number> One for Rect<T> {
    const ONE: Self = Self {
        min: Point::ONE,
        max: Point::ONE,
    };
}
const impl<T: [const] Number + Min> Min for Rect<T> {
    const MIN: Self = Self {
        min: Point::MIN,
        max: Point::MIN,
    };
}
const impl<T: [const] Number + Max + Min> Max for Rect<T> {
    const MAX: Self = Self {
        min: Point::MIN,
        max: Point::MAX,
    };
}

const impl<T: [const] Zero> Zero for Bounds<T> {
    const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };
}
const impl<T: [const] One> One for Bounds<T> {
    const ONE: Self = Self {
        origin: Point::ONE,
        size: Size::ONE,
    };
}
const impl<T: [const] Min> Min for Bounds<T> {
    const MIN: Self = Self {
        origin: Point::MIN,
        size: Size::MIN,
    };
}
const impl<T: [const] Max> Max for Bounds<T> {
    const MAX: Self = Self {
        origin: Point::MAX,
        size: Size::MAX,
    };
}

const impl<T: [const] Zero> Zero for Size<T> {
    const ZERO: Self = Self {
        width: T::ZERO,
        height: T::ZERO,
    };
}
const impl<T: [const] One> One for Size<T> {
    const ONE: Self = Self {
        width: T::ONE,
        height: T::ONE,
    };
}
const impl<T: [const] Min> Min for Size<T> {
    const MIN: Self = Self {
        width: T::MIN,
        height: T::MIN,
    };
}
const impl<T: [const] Max> Max for Size<T> {
    const MAX: Self = Self {
        width: T::MAX,
        height: T::MAX,
    };
}

const impl<T: [const] Zero> Zero for Edges<T> {
    const ZERO: Self = Self {
        top: T::ZERO,
        right: T::ZERO,
        bottom: T::ZERO,
        left: T::ZERO,
    };
}
const impl<T: [const] One> One for Edges<T> {
    const ONE: Self = Self {
        top: T::ONE,
        right: T::ONE,
        bottom: T::ONE,
        left: T::ONE,
    };
}
const impl<T: [const] Min> Min for Edges<T> {
    const MIN: Self = Self {
        top: T::MIN,
        right: T::MIN,
        bottom: T::MIN,
        left: T::MIN,
    };
}
const impl<T: [const] Max> Max for Edges<T> {
    const MAX: Self = Self {
        top: T::MAX,
        right: T::MAX,
        bottom: T::MAX,
        left: T::MAX,
    };
}

const impl<T: [const] Zero> Zero for Sides<T> {
    const ZERO: Self = Self {
        horizontal: T::ZERO,
        vertical: T::ZERO,
    };
}
const impl<T: [const] One> One for Sides<T> {
    const ONE: Self = Self {
        horizontal: T::ONE,
        vertical: T::ONE,
    };
}
const impl<T: [const] Min> Min for Sides<T> {
    const MIN: Self = Self {
        horizontal: T::MIN,
        vertical: T::MIN,
    };
}
const impl<T: [const] Max> Max for Sides<T> {
    const MAX: Self = Self {
        horizontal: T::MAX,
        vertical: T::MAX,
    };
}

const impl<T: [const] Zero> Zero for Line<T> {
    const ZERO: Self = Self {
        start: Point::ZERO,
        end: Point::ZERO,
    };
}

const impl<T: [const] One> One for Line<T> {
    const ONE: Self = Self {
        start: Point::ONE,
        end: Point::ONE,
    };
}

const impl<T: [const] Min> Min for Line<T> {
    const MIN: Self = Self {
        start: Point::MIN,
        end: Point::MIN,
    };
}

const impl<T: [const] Max> Max for Line<T> {
    const MAX: Self = Self {
        start: Point::MAX,
        end: Point::MAX,
    };
}
