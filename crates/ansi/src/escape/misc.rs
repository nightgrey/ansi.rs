use crate::CostModel;

sequence!(
    /// [REP] - Repeat
    ///
    /// Repeat the preceding character `n` times.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **b**
    ///
    /// ## Parameters
    /// - `Pn` is the number of times to repeat the preceding character.
    ///
    /// [`REP`]: https://vt100.net/docs/vt510-rm/REP.html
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
