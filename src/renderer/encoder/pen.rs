use ansi::Style;
use derive_more::{Deref, DerefMut};
use geometry::Point;
use std::ops;

#[derive(Debug, Clone, Copy, PartialEq, Default, Deref, DerefMut)]
pub struct Pen {
    #[deref]
    #[deref_mut]
    pub point: Option<Point>,
    pub style: Style,
}

impl Pen {
    pub fn move_to(&mut self, to: Point) {
        self.point = Some(to);
    }

    pub fn move_by(&mut self, by: Point) {
        *self.point.get_or_insert_default() += by;
    }

    #[inline]
    pub fn home(&mut self) {
        self.point = None;
    }

    #[inline]
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.point.is_some()
    }

    #[inline]
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        self.point.is_none()
    }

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

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Range {
    pub start: u16,
    pub end: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Span {
    pub x: Range,
    pub y: u16,
}

impl Span {
    #[must_use]
    pub fn new(x: ops::Range<u16>, y: u16) -> Self {
        Self {
            y,
            x: Range {
                start: x.start,
                end: x.end,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RangedCursor {
    pub span: Option<Span>,
    /// `None` = no style emitted yet this stream. It must start unknown, not
    /// `Style::default()`: the terminal's SGR state persists across frames
    /// (the Encoder's pen carries it), so a stream whose first cells are
    /// unstyled still has to say so — deduping against an assumed default
    /// would silently inherit whatever the previous frame left set.
    pub style: Option<Style>,
}

impl RangedCursor {
    #[inline]
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.span.is_some()
    }

    #[inline]
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        self.span.is_none()
    }

    #[inline]
    pub fn forget(&mut self) {
        self.span = None;
    }
}

impl AsMut<Option<Span>> for RangedCursor {
    #[inline]
    fn as_mut(&mut self) -> &mut Option<Span> {
        &mut self.span
    }
}

impl AsRef<Option<Span>> for RangedCursor {
    #[inline]
    fn as_ref(&self) -> &Option<Span> {
        &self.span
    }
}
