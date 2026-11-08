use std::ops;

/// A half-open `start..end` column range, `Copy` and total-ordered by its
/// ends.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpanRange {
    /// First column, inclusive.
    pub start: u16,
    /// Last column, exclusive.
    pub end: u16,
}

/// A run of cells on one row: a [`SpanRange`] of columns at row `y`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Span {
    /// The columns the run covers.
    pub x: SpanRange,
    /// The row the run sits on.
    pub y: u16,
}

impl Span {
    /// Build a span from a column range and a row.
    #[must_use]
    pub fn new(x: ops::Range<u16>, y: u16) -> Self {
        Self {
            y,
            x: SpanRange {
                start: x.start,
                end: x.end,
            },
        }
    }
}
