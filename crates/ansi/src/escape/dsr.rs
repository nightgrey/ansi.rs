use crate::CostModel;
use geometry::Point;

sequence!(
    /// [CPR](https://vt100.net/docs/vt510-rm/CPR.html) — Cursor Position Report
    ///
    /// This control function is the response to a Device Status Report (DSR)
    /// report for cursor position (CSI 6 n). It reports the current cursor
    /// position as line and column.
    ///
    /// ## Format
    ///
    /// **CSI** *Pl* ; *Pc* **R**
    ///
    /// ## Parameters
    /// - `Pl` is the current line number (1-based).
    /// - `Pc` is the current column number (1-based).
    pub struct CursorPositionReport(pub u16, pub u16) => |this, w| {
        write!(w, "\x1B[{};{}R", this.1 + 1, this.0 + 1)
    }
);

impl From<Point> for CursorPositionReport {
    fn from(value: Point) -> Self {
        Self(value.x, value.y)
    }
}

impl CostModel for CursorPositionReport {
    fn cost(&self) -> usize {
        // CSI Pl ; Pc R  →  \x1B [ digits ; digits R
        2 + (self.0 + 1).cost() + 1 + (self.1 + 1).cost() + 1
    }
}

sequence!(
    /// [CPR](https://vt100.net/docs/vt510-rm/CPR.html) — Cursor Position Request
    ///
    /// Requests the terminal to report its current cursor position.
    /// The terminal responds with a [CursorPositionReport].
    ///
    /// ## Format
    ///
    /// **CSI** `6` `n`
    pub struct CursorPositionRequest => |this, w| {
        write!(w, "\x1B[6n")
    }
);

impl CostModel for CursorPositionRequest {
    fn cost(&self) -> usize {
        // CSI 6 n  →  \x1B [ 6 n
        3
    }
}

sequence!(
    /// [DECXCPR](https://vt100.net/docs/vt510-rm/DECXCPR.html) — Extended
    /// Cursor Position Request.
    ///
    /// Requests the cursor position with the private `?` marker. The reply is
    /// `CSI ? Pl ; Pc R`, which — unlike a plain CPR — is unambiguous even on
    /// the first row, where `CSI 1 ; <n> R` is also a modified F3 key.
    ///
    /// ## Format
    ///
    /// **CSI** `?` `6` `n`
    pub struct ExtendedCursorPositionRequest => |this, w| {
        write!(w, "\x1B[?6n")
    }
);

impl CostModel for ExtendedCursorPositionRequest {
    fn cost(&self) -> usize {
        // CSI ? 6 n  →  \x1B [ ? 6 n
        4
    }
}
