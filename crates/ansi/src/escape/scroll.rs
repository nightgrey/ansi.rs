use crate::CostModel;

sequence!(
    /// [SU] — Scroll Up (Pan Down)
    ///
    /// Scrolls the user window down a specified number of lines in page memory.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **S**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to scroll. Default: 1.
    ///
    /// ## Description
    /// This control function moves the user window down a specified number of lines in
    /// page memory. Pn new lines appear at the bottom of the display. Pn old lines
    /// disappear at the top of the display. You cannot pan past the bottom margin of
    /// the current page.
    ///
    /// [`SU`]: https://vt100.net/docs/vt510-rm/SU.html
    pub struct ScrollUp(pub usize) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[S")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}S", this.0)
        } else {
            Ok(())
        }
    }
);

sequence!(
    /// [SD] — Scroll Down (Pan Up)
    ///
    /// Scrolls the user window up a specified number of lines in page memory.
    ///
    /// ## Format
    ///
    /// **CSI** *Pn* **T**
    ///
    /// ## Parameters
    /// - `Pn` is the number of lines to scroll. Default: 1.
    ///
    /// ## Description
    /// This control function moves the user window up a specified number of lines in
    /// page memory. Pn new lines appear at the top of the display. Pn old lines
    /// disappear at the bottom of the display. You cannot pan past the top margin of
    /// the current page.
    ///
    /// [`SD`]: https://vt100.net/docs/vt510-rm/SD.html
    pub struct ScrollDown(pub usize) => |this, w| {
        if this.0 == 1 {
            write!(w, "\x1B[T")
        } else if this.0 > 1 {
            write!(w, "\x1B[{}T", this.0)
        } else {
            Ok(())
        }
    }
);

sequence!(
    /// [RI] — Reverse Index
    ///
    /// Moves the cursor up one line in the same column. If the cursor is at the
    /// top margin, the page scrolls down.
    ///
    /// ## Format
    ///
    /// **ESC** **M**
    ///
    /// [`RI`]: https://vt100.net/docs/vt510-rm/RI.html
    pub struct ReverseIndex => |this, w| {
        write!(w, "\x1BM")
    }
);

impl CostModel for ReverseIndex {
    fn cost(&self) -> usize {
        2 // \x1B M
    }
}
