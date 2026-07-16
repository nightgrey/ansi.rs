use crate::CostModel;

sequence!(
    /// [ICH] — Insert Character
    ///
    /// Inserts `Pn` blank characters at the cursor position (without moving
    /// the cursor). Characters at and right of the cursor shift right; the
    /// rightmost characters on the line are lost.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **@**
    ///
    /// ## Parameters
    /// - `Pn` is the number of blank characters to insert. Default: 1.
    ///
    /// ## Description
    /// The inserted blanks take the current background color (BCE) but no
    /// other attributes. ICH has no effect outside the scrolling margins.
    ///
    /// [`ICH`]: https://vt100.net/docs/vt510-rm/ICH.html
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
    /// [DCH] — Delete Character
    ///
    /// Deletes `Pn` characters at the cursor position (without moving the
    /// cursor). Characters right of the deleted ones shift left; blanks
    /// fill in from the right margin.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **P**
    ///
    /// ## Parameters
    /// - `Pn` is the number of characters to delete. Default: 1.
    ///
    /// ## Description
    /// The blanks shifting in from the right margin take the current
    /// background color (BCE) but no other attributes. DCH has no effect
    /// outside the scrolling margins.
    ///
    /// [`DCH`]: https://vt100.net/docs/vt510-rm/DCH.html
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
