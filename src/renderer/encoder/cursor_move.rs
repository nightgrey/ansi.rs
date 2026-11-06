use ansi::control::{BS, LF};
use ansi::{
    CostModel, CursorBackward, CursorDown, CursorForward, CursorUp, Escape,
    HorizontalPositionAbsolute, ReverseIndex, VerticalPositionAbsolute,
};
use maybe::Maybe;

/// The cheapest *relative* cursor movement `from` → `to`, one
/// [`Movement`] per axis (y first). Translated from cellbuf's
/// `relativeCursorMove` (screen.go); returns a plan instead of writing so
/// [`move_to`](crate::renderer::Pen::move_to) can cost whole alternatives against each
/// other before anything hits the wire.
///
/// Not translated: hard-tab movement (needs a `TabStops` model + capability
/// gating) and the primary screen's `\n`-forcing row-creation machinery —
/// both parked in NEXT.md with inline mode. The `\n` candidate below is
/// the pure cost optimization; the `height` guard keeps it inside the
/// screen so a chosen `\n` can never scroll.
#[derive(Maybe, PartialEq)]
pub enum Movement {
    #[maybe(none)]
    /// Nothing to do on this axis — a finished plan's `None` costs 0; during
    /// planning it means "no candidate yet" (guarded via [`Movement::is_none`]).
    None,
    /// Jump straight to a row (CUP-style, absolute row).
    Vertical(VerticalPositionAbsolute),
    /// Jump straight to a column within the current row.
    Horizontal(HorizontalPositionAbsolute),
    /// Move down `n` rows.
    Down(CursorDown),
    /// Move up `n` rows.
    Up(CursorUp),
    /// Move right `n` columns.
    Forward(CursorForward),
    /// Move left `n` columns.
    Backward(CursorBackward),
    /// `\n` × n
    Newline(u16),
    /// `\b` × n
    Backspace(u16),
    /// Moves the cursor up one line in the same column. If the cursor is at the
    /// top margin, the page scrolls down.
    ReverseIndex,
}

impl CostModel for Movement {
    fn cost(&self) -> usize {
        match self {
            Movement::None => 0,
            Movement::Vertical(c) => c.cost(),
            Movement::Horizontal(c) => c.cost(),
            Movement::Down(c) => c.cost(),
            Movement::Up(c) => c.cost(),
            Movement::Forward(c) => c.cost(),
            Movement::Backward(c) => c.cost(),
            Movement::Newline(n) | Movement::Backspace(n) => usize::from(*n),
            Movement::ReverseIndex => ReverseIndex.cost(),
        }
    }
}

impl Escape for Movement {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        match self {
            Movement::None => Ok(()),
            Movement::Vertical(c) => c.escape(w),
            Movement::Horizontal(c) => c.escape(w),
            Movement::Down(c) => c.escape(w),
            Movement::Up(c) => c.escape(w),
            Movement::Forward(c) => c.escape(w),
            Movement::Backward(c) => c.escape(w),
            Movement::Newline(n) => {
                for _ in 0..*n {
                    w.write_all(&[LF])?;
                }
                Ok(())
            }
            Movement::Backspace(n) => {
                for _ in 0..*n as usize {
                    w.write_all(&[BS])?;
                }
                Ok(())
            }
            Movement::ReverseIndex => ReverseIndex.escape(w),
        }
    }
}
