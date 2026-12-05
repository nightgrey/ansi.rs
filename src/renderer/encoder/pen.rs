use ansi::Style;
use derive_more::{Deref, DerefMut};
use geometry::Point;
use maybe::Maybe;
use number::SaturatingAdd;
use std::ops;

/// The encoder's pen: where the cursor is assumed to be, and which style is
/// assumed active.
///
/// `point` is `None` until the first placement — an unknown pen must not
/// assume the terminal's cursor sits anywhere in particular.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
pub struct Pen {
    /// The cursor position the wire state is assumed to be at.
    #[deref]
    #[deref_mut]
    pub point: Option<Point>,
    /// The SGR style the wire state is assumed to carry.
    pub style: Style,
}

impl Pen {
    /// Assume the cursor is at `to`, wherever it actually is.
    pub fn move_to(&mut self, to: Point) {
        self.point = Some(to);
    }

    /// Advance the assumed cursor position by `by`.
    pub fn move_by(&mut self, by: Point) {
        self.point
            .replace(self.point.unwrap_or(Point::ZERO).saturating_add(by));
    }

    /// Forget where the cursor is.
    #[inline]
    pub fn home(&mut self) {
        self.point = None;
    }

    /// `true` when the pen knows where the cursor is.
    #[inline]
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.point.is_some()
    }

    /// `true` when the pen does not know where the cursor is.
    #[inline]
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        self.point.is_none()
    }

    /// Forget both the cursor position and the style.
    #[inline]
    pub fn clear(&mut self) {
        self.point = None;
        self.style = Style::default();
    }
}
const impl PartialEq<Option<Point>> for Pen {
    #[inline]
    fn eq(&self, other: &Option<Point>) -> bool {
        PartialEq::eq(&self.point, other)
    }
}

const impl PartialEq<Point> for Pen {
    #[inline]
    fn eq(&self, other: &Point) -> bool {
        PartialEq::eq(&self.point, &Some(*other))
    }
}
const impl PartialEq<Style> for Pen {
    #[inline]
    fn eq(&self, other: &Style) -> bool {
        PartialEq::eq(&self.style, other)
    }
}

const impl AsMut<Option<Point>> for Pen {
    #[inline]
    fn as_mut(&mut self) -> &mut Option<Point> {
        &mut self.point
    }
}

const impl AsRef<Option<Point>> for Pen {
    #[inline]
    fn as_ref(&self) -> &Option<Point> {
        &self.point
    }
}
