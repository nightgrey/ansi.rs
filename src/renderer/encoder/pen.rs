use ansi::Style;
use derive_more::{Deref, DerefMut};
use geometry::Point;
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
        *self.point.get_or_insert_default() += by;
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

/// A half-open `start..end` column range, `Copy` and total-ordered by its
/// ends.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Range {
    /// First column, inclusive.
    pub start: u16,
    /// Last column, exclusive.
    pub end: u16,
}

/// A run of cells on one row: a [`Range`] of columns at row `y`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Span {
    /// The columns the run covers.
    pub x: Range,
    /// The row the run sits on.
    pub y: u16,
}

impl Span {
    /// Build a span from a column range and a row.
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

/// The encoder's position *within* one output stream: the run of cells
/// currently being emitted and the style emitted so far.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RangedCursor {
    /// The run of cells the stream has placed so far, if any.
    pub span: Option<Span>,
    /// `None` = no style emitted yet this stream. It must start unknown, not
    /// `Style::default()`: the terminal's SGR state persists across frames
    /// (the Encoder's pen carries it), so a stream whose first cells are
    /// unstyled still has to say so — deduping against an assumed default
    /// would silently inherit whatever the previous frame left set.
    pub style: Option<Style>,
}

impl RangedCursor {
    /// `true` when the stream has placed cells and knows where it is.
    #[inline]
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.span.is_some()
    }

    /// `true` when the stream has not placed any cells yet.
    #[inline]
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        self.span.is_none()
    }

    /// Forget the run — the next cell starts a new one.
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
