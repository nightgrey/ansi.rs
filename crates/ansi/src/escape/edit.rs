use crate::CostModel;

sequence!(
    /// [REP](https://vt100.net/docs/vt510-rm/REP.html) — Repeat
    ///
    /// Repeat the preceding character `Pn` times.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **b**
    ///
    /// ## Parameters
    /// - `Pn` is the number of times to repeat the preceding character.
    pub struct Repeat(pub usize) => |this, w| {
        write!(w, "\x1B[{}b", this.0)
    }
);

impl CostModel for Repeat {
    fn cost(&self) -> usize {
        // \x1B [ digits b — the count is written verbatim
        2 + (self.0 as u16).cost() + 1
    }
}

sequence!(
    /// [IL](https://vt100.net/docs/vt510-rm/IL.html) — Insert Line
    ///
    /// Inserts `Pn` blank lines at the cursor position. Existing lines are
    /// pushed down.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **L**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to insert. Default: 1.
    pub struct InsertLine(pub u16) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[L")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}L", this.0)
        } else {
            Ok(())
        }
    }
);

sequence!(
    /// [DL](https://vt100.net/docs/vt510-rm/DL.html) — Delete Line
    ///
    /// Deletes `Pn` lines at the cursor position. Lines below are pulled up.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **M**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to delete. Default: 1.
    pub struct DeleteLine(pub u16) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[M")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}M", this.0)
        } else {
            Ok(())
        }
    }
);
sequence!(
    /// [ICH](https://vt100.net/docs/vt510-rm/ICH.html) — Insert Character
    ///
    /// Inserts `Pn` blank characters at the cursor position (without moving
    /// the cursor). Characters at and right of the cursor shift right; the
    /// rightmost characters on the line are lost. The inserted blanks take
    /// the current background color (BCE) but no other attributes. ICH has
    /// no effect outside the scrolling margins.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **@**
    ///
    /// ## Parameters
    /// - `Pn` is the number of blank characters to insert. Default: 1.
    pub struct InsertCharacter(pub usize) => |this, w| {
        if this.0 > 0 {
            write!(w, "\x1B[{}@", this.0)
        } else {
            Ok(())
        }
    }
);

impl CostModel for InsertCharacter {
    fn cost(&self) -> usize {
        match self.0 {
            0 => 0,
            // \x1B [ digits @ — the count is written verbatim, even for 1
            n => 2 + (n as u16).cost() + 1,
        }
    }
}

sequence!(
    /// [DCH](https://vt100.net/docs/vt510-rm/DCH.html) — Delete Character
    ///
    /// Deletes `Pn` characters at the cursor position (without moving the
    /// cursor). Characters right of the deleted ones shift left; blanks
    /// fill in from the right margin. The blanks take the current background
    /// color (BCE) but no other attributes. DCH has no effect outside the
    /// scrolling margins.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **P**
    ///
    /// ## Parameters
    /// - `Pn` is the number of characters to delete. Default: 1.
    pub struct DeleteCharacter(pub usize) => |this, w| {
        if this.0 > 0 {
            write!(w, "\x1B[{}P", this.0)
        } else {
            Ok(())
        }
    }
);

impl CostModel for DeleteCharacter {
    fn cost(&self) -> usize {
        match self.0 {
            0 => 0,
            // \x1B [ digits P — the count is written verbatim, even for 1
            n => 2 + (n as u16).cost() + 1,
        }
    }
}
