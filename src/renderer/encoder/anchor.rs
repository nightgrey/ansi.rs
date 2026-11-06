use geometry::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// Viewport coordinates *are* screen coordinates.
    #[default]
    Absolute,
    /// Viewport coordinates are relative to a known screen origin.
    Relative(Point),
}

impl Anchor {
    /// Lifts a viewport-local point into screen coordinates.
    #[must_use]
    pub fn to_screen(self, point: Point) -> Point {
        match self {
            Self::Absolute => point,
            Self::Relative(origin) => Point::new(
                origin.x.saturating_add(point.x),
                origin.y.saturating_add(point.y),
            ),
        }
    }
}
