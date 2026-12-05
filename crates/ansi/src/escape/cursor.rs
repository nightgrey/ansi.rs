use crate::escape::relative_cursor_cost;
use crate::{CostModel, sequence};
use derive_more::{Deref, DerefMut};
use geometry::Point;

sequence!(
    /// [DECSCUSR](https://vt100.net/docs/vt510-rm/DECSCUSR.html) — Set Cursor Style
    ///
    /// Select the style of the cursor on the screen.
    ///
    /// ## Format
    ///
    /// **CSI** *Ps* **SP** q
    ///
    /// ## Parameters
    /// - `Ps` indicates the style of the cursor.
    ///
    /// This sequence causes the cursor to be displayed in a different style when the cursor is enabled.
    #[derive(Default)]
    pub enum SetCursorStyle {
        #[default]
        /// Blink Block
        Default = 0,
        /// Blink Block
        BlinkBlock = 1,
        /// Steady Block
        SteadyBlock = 2,
        /// Blink Underline
        BlinkUnderline = 3,
        /// Steady Underline
        SteadyUnderline = 4,
    } => |this, w| {
        write!(w, "\x1B[{} q", *this as usize)
    }
);

impl CostModel for SetCursorStyle {
    fn cost(&self) -> usize {
        2 + 1 + 1 + 1
    }
}
sequence!(
    /// [CUP](https://vt100.net/docs/vt510-rm/CUP.html) — Cursor Position
    ///
    /// This control function moves the cursor to the specified line and column. The starting point for lines and columns depends on the setting of origin mode (DECOM). CUP applies only to the current page.
    ///
    /// ## Format
    ///
    /// **CSI** *PI* ; *Pc* **H**
    ///
    /// ## Parameters
    /// - `PI` is the number of the line to move to. If PI is 0 or 1, then the cursor moves to line 1.
    ///
    /// - `Pc` is the number of the column to move to. If Pc is 0 or 1, then the cursor moves to column 1.
    pub struct CursorPosition(pub u16, pub u16) => |this, w| {
        write!(w, "\x1B[{};{}H", this.1 + 1, this.0 + 1)
    }
);

impl From<Point> for CursorPosition {
    fn from(value: Point) -> Self {
        Self(value.x, value.y)
    }
}

impl CostModel for CursorPosition {
    fn cost(&self) -> usize {
        // CSI Pl ; Pc H  →  \x1B [ digits ; digits H
        2 + (self.0 + 1).cost() + 1 + (self.1 + 1).cost() + 1
    }
}
sequence!(
    /// [CUB](https://vt100.net/docs/vt510-rm/CUB.html) — Cursor Backward
    ///
    /// Moves the cursor to the left by a specified number of columns. The
    /// cursor stops at the left border of the page.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **D**
    ///
    /// ## Parameters
    /// - `Pn` is the number of columns to move the cursor to the left.
    #[derive(Deref, DerefMut)]
    pub struct CursorBackward(pub u16) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[D")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}D", this.0)
        } else {
            Ok(())
        }
    }
);

impl CostModel for CursorBackward {
    fn cost(&self) -> usize {
        match self.0 {
            0 => 0,
            1 => 3,
            // CSI Pn X — the parameter is written verbatim (no 1-based shift).
            n => 2 + n.cost() + 1,
        }
    }
}

sequence!(
    /// [CUD](https://vt100.net/docs/vt510-rm/CUD.html) — Cursor Down
    ///
    /// Moves the cursor down a specified number of lines in the same column.
    /// The cursor stops at the bottom margin. If the cursor is already below
    /// the bottom margin, then it stops at the bottom line.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **B**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to move the cursor down.
    #[derive(Deref, DerefMut)]
    pub struct CursorDown(pub u16) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[B")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}B", this.0)
        } else {
            Ok(())
        }
    }
);

impl CostModel for CursorDown {
    fn cost(&self) -> usize {
        relative_cursor_cost(self.0)
    }
}
sequence!(
    /// [CUF](https://vt100.net/docs/vt510-rm/CUF.html) — Cursor Forward
    ///
    /// Moves the cursor to the right by a specified number of columns. The
    /// cursor stops at the right border of the page.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **C**
    ///
    /// ## Parameters
    /// - `Pn` is the number of columns to move the cursor to the right.
    #[derive(Deref, DerefMut)]
    pub  struct CursorForward(pub u16) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[C")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}C", this.0)
        } else {
            Ok(())
        }
    }
);

impl CostModel for CursorForward {
    fn cost(&self) -> usize {
        relative_cursor_cost(self.value())
    }
}
sequence!(
    /// [CUU](https://vt100.net/docs/vt510-rm/CUU.html) — Cursor Up
    ///
    /// Moves the cursor up a specified number of lines in the same column.
    /// The cursor stops at the top margin. If the cursor is already above the
    /// top margin, then it stops at the top line.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **A**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to move the cursor up.
    #[derive(Deref, DerefMut)]
    pub struct CursorUp(pub u16) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[A")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}A", this.0)
        } else {
            Ok(())
        }
    }
);

impl CostModel for CursorUp {
    fn cost(&self) -> usize {
        relative_cursor_cost(self.value())
    }
}

sequence!(
    /// [CPL](https://vt100.net/docs/vt510-rm/CPL.html) — Cursor Previous Line
    ///
    /// Move the cursor to the preceding line: the active position is moved to
    /// the first character of the n-th preceding line.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **F**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to move (default: 1).
    #[derive(Deref, DerefMut)]
    pub struct CursorPreviousLine(pub u16) => |this, w| {
        write!(w, "\x1B[{}F", this.0)
    }
);

/// The DEC short name for [`CursorPreviousLine`].
pub type CPL = CursorPreviousLine;

sequence!(
    /// [CNL](https://vt100.net/docs/vt510-rm/CNL.html) — Cursor Next Line
    ///
    /// Move the cursor to the next line: the active position is moved to the
    /// first character of the n-th following line.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **E**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to move (default: 1).
    #[derive(Deref, DerefMut)]
    pub struct CursorNextLine(pub u16) => |this, w| {
        write!(w, "\x1B[{}E", this.0)
    }
);

/// The DEC short name for [`CursorNextLine`].
pub type CNL = CursorNextLine;

sequence!(
    /// [CHT](https://vt100.net/docs/vt510-rm/CHT.html) — Cursor Horizontal
    /// Forward Tabulation
    ///
    /// Move the active position n tabs forward, to the character position
    /// corresponding to the following n-th horizontal tabulation stop.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **I**
    ///
    /// ## Parameters
    /// - `Pn` is the number of tabs to move forward (default: 1).
    #[derive(Deref, DerefMut)]
    pub struct CursorHorizontalForwardTabulation(pub u16) => |this, w| {
        write!(w, "\x1B[{}I", this.0)
    }
);
/// The DEC short name for [`CursorHorizontalForwardTabulation`].
pub type CHF = CursorHorizontalForwardTabulation;

sequence!(
    /// [CBT](https://vt100.net/docs/vt510-rm/CBT.html) — Cursor Backward
    /// Tabulation
    ///
    /// Move the active position n tabs backward, to the character position
    /// corresponding to the n-th preceding horizontal tabulation stop. If an
    /// attempt is made to move the active position past the first character
    /// position on the line, then it stays at column one.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **Z**
    ///
    /// ## Parameters
    /// - `Pn` is the number of tabs to move backward (default: 1).
    #[derive(Deref, DerefMut)]
    pub struct CursorBackwardTabulation(pub u16) => |this, w| {
        write!(w, "\x1B[{}Z", this.0)
    }
);

/// The DEC short name for [`CursorBackwardTabulation`].
pub type CBT = CursorBackwardTabulation;

sequence!(
    /// [CR](https://vt100.net/docs/vt510-rm/CR.html) — Carriage Return
    ///
    /// Moves the cursor to the left margin on the current line.
    ///
    /// ## Format
    ///
    /// **CR** (0/13)
    ///
    /// ## Description
    ///
    /// This control character moves the cursor to the beginning of the current line
    /// (left margin). If New Line mode (LNM) is set, it also performs a line feed.
    pub struct CarriageReturn => |this, w| {
        write!(w, "\r")
    }
);

sequence!(
    /// [CHA](https://vt100.net/docs/vt510-rm/CHA.html) — Cursor Horizontal
    /// Absolute
    ///
    /// Move the active position to the n-th character of the active line. If
    /// an attempt is made to move past the last position on the line, the
    /// active position stops at the last position.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **G**
    ///
    /// ## Parameters
    /// - `Pn` is the column number (0-indexed, converted to 1-indexed).
    ///   Default: 0 (column 1).
    pub struct CursorHorizontalAbsolute(pub u16) => |this, w| {
        write!(w, "\x1B[{}G", this.0 + 1)
    }
);

impl CostModel for CursorHorizontalAbsolute {
    fn cost(&self) -> usize {
        3 + (self.0.saturating_add(1)).cost()
    }
}

sequence!(
    /// [VPA](https://vt100.net/docs/vt510-rm/VPA.html) — Vertical Position
    /// Absolute
    ///
    /// Move the cursor to line Pn. If an attempt is made to move the active
    /// position below the last line, it stops on the last line.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **d**
    ///
    /// ## Parameters
    /// - `Pn` is the line number (0-indexed, converted to 1-indexed).
    ///   Default: 0 (line 1).
    pub struct VerticalPositionAbsolute(pub u16) => |this, w| {
        write!(w, "\x1B[{}d", this.0 + 1)
    }
);

impl CostModel for VerticalPositionAbsolute {
    fn cost(&self) -> usize {
        // \x1B [ digits d
        2 + (self.0 + 1).cost() + 1
    }
}
sequence!(
    /// [HPA](https://vt100.net/docs/vt510-rm/HPA.html) — Horizontal Position
    /// Absolute
    ///
    /// Move the active position to the n-th horizontal position of the active
    /// line. If an attempt is made to move past the last position on the
    /// line, it stops at the last position.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **`**
    ///
    /// ## Parameters
    /// - `Pn` is the column number (0-indexed, converted to 1-indexed).
    ///   Default: 0 (column 1).
    pub struct HorizontalPositionAbsolute(pub u16) => |this, w| {
        write!(w, "\x1B[{}`", this.0 + 1)
    }
);

impl CostModel for HorizontalPositionAbsolute {
    fn cost(&self) -> usize {
        // \x1B [ digits `
        2 + (self.0 + 1).cost() + 1
    }
}
sequence!(
    /// [DECSC](https://vt100.net/docs/vt510-rm/DECSC.html) — Save Cursor
    ///
    /// ## Format
    ///
    /// **ESC** 7
    ///
    /// Saves the current cursor state in the terminal's memory:
    /// - Cursor position
    /// - Character attributes set by the SGR command
    /// - Character sets (G0, G1, G2, or G3) currently in GL and GR
    /// - Wrap flag (autowrap or no autowrap)
    /// - State of origin mode (DECOM)
    /// - Selective erase attribute
    /// - Any single shift 2 (SS2) or single shift 3 (SS3) functions sent
    ///
    pub struct SaveCursor => |this, w| {
        write!(w, "\x1B7")
    }
);

sequence!(
    /// [DECRC](https://vt100.net/docs/vt510-rm/DECRC.html) — Restore Cursor
    ///
    /// Restores the terminal to the state saved by DECSC.
    ///
    /// ## Format
    ///
    /// **ESC** 8
    ///
    /// If nothing was saved by DECSC, then DECRC performs the following actions:
    /// - Moves the cursor to the home position (upper left of screen).
    /// - Resets origin mode (DECOM).
    /// - Turns all character attributes off (normal setting).
    /// - Maps the ASCII character set into GL, and the DEC Supplemental Graphic set into GR.
    ///
    pub struct RestoreCursor => |this, w| {
        write!(w, "\x1B8")
    }
);

sequence!(
    /// [CUP](https://vt100.net/docs/vt510-rm/CUP.html) — Cursor Position
    /// (Home)
    ///
    /// Moves the cursor to the home position — the upper-left corner of the
    /// screen (line 1, column 1).
    ///
    /// ## Format
    ///
    /// **CSI** **H** (or **CSI** 1 **;** 1 **H**)
    pub struct Home => |this, w| {
        write!(w, "\x1B[H")
    }
);

impl CostModel for Home {
    fn cost(&self) -> usize {
        3 // \x1B [ H
    }
}
