use ansi::Style;
use geometry::Point;
use std::ops;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pen {
    pub point: Option<Point>,
    pub style: Style,
}

impl Pen {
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
    #[must_use]
    pub fn point(&self) -> Option<Point> {
        self.point
    }

    #[inline]
    pub fn home(&mut self) {
        self.point = None;
    }

    #[inline]
    pub fn clear(&mut self) {
        self.point = None;
        self.style = Style::default();
    }
}

impl AsMut<Option<Point>> for Pen {
    #[inline]
    fn as_mut(&mut self) -> &mut Option<Point> {
        &mut self.point
    }
}

impl AsRef<Option<Point>> for Pen {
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
