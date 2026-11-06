use crate::CostModel;

sequence!(
    /// [EL](https://vt100.net/docs/vt510-rm/EL.html) — Erase in Line (to end)
    ///
    /// Erases characters from the cursor through the end of the line,
    /// clearing all character attributes from the erased positions. EL works
    /// inside or outside the scrolling margins.
    ///
    /// ## Format
    ///
    /// **CSI** **K** (or **CSI** 0 **K**)
    pub struct EraseLineToEnd => |this, w| {
        write!(w, "\x1B[K")
    }
);

impl CostModel for EraseLineToEnd {
    fn cost(&self) -> usize {
        3 // \x1B [ K
    }
}

sequence!(
    /// [EL](https://vt100.net/docs/vt510-rm/EL.html) — Erase in Line (to start)
    ///
    /// Erases characters from the beginning of the line through the cursor,
    /// clearing all character attributes from the erased positions.
    ///
    /// ## Format
    ///
    /// **CSI** 1 **K**
    pub struct EraseLineToStart => |this, w| {
        write!(w, "\x1B[1K")
    }
);

impl CostModel for EraseLineToStart {
    fn cost(&self) -> usize {
        4 // \x1B [ 1 K
    }
}

sequence!(
    /// [ED](https://vt100.net/docs/vt510-rm/ED.html) — Erase in Display (to end)
    ///
    /// Erases characters from the cursor through the end of the display.
    /// Erased lines become single-height, single-width lines with all visual
    /// character attributes cleared. ED works inside or outside the scrolling
    /// margins.
    ///
    /// ## Format
    ///
    /// **CSI** **J** (or **CSI** 0 **J**)
    pub struct EraseDisplayToEnd => |this, w| {
        write!(w, "\x1B[J")
    }
);

sequence!(
    /// [ED](https://vt100.net/docs/vt510-rm/ED.html) — Erase in Display (entire)
    ///
    /// Erases the complete display, in a fast, efficient manner. Erased lines
    /// become single-height, single-width lines with all visual character
    /// attributes cleared. ED works inside or outside the scrolling margins.
    ///
    /// ## Format
    ///
    /// **CSI** 2 **J**
    pub struct EraseDisplay => |this, w| {
        write!(w, "\x1B[2J")
    }
);

sequence!(
    /// [ECH](https://vt100.net/docs/vt510-rm/ECH.html) — Erase Character
    ///
    /// Erases `Pn` characters at and to the right of the cursor position
    /// (without moving the cursor), clearing character attributes from the
    /// erased positions. ECH works inside or outside the scrolling margins.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **X**
    ///
    /// ## Parameters
    /// - `Pn` is the number of characters to erase. Default: 1.
    pub struct EraseCharacter(pub usize) => |this, w| {
        if this.0 > 0 {
            write!(w, "\x1B[{}X", this.0)
        } else {
            Ok(())
        }
    }
);

impl CostModel for EraseCharacter {
    fn cost(&self) -> usize {
        match self.0 {
            0 => 0,
            // \x1B [ digits X — the count is written verbatim, even for 1
            n => 2 + (n as u16).cost() + 1,
        }
    }
}
