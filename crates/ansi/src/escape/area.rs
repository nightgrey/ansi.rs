use crate::Escape;

/// [DECSTBM](https://vt100.net/docs/vt510-rm/DECSTBM.html) — Set Top and
/// Bottom Margins
///
/// Sets the top and bottom margins for the current page. Scrolling cannot
/// be performed outside the margins.
///
/// ## Format
///
/// **CSI** *Pt* **;** *Pb* **r**
///
/// ## Parameters
/// - `Pt` is the line number for the top margin
/// - `Pb` is the line number for the bottom margin
///
/// ## Notes
/// - The value of the top margin (`Pt`) must be less than the bottom margin (`Pb`)
/// - The maximum size of the scrolling region is the page size
/// - DECSTBM moves the cursor to column 1, line 1 of the page
/// - Default margins are at the page limits
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SetTopBottomMargins {
    /// No margins — the scroll region spans the whole page (`ESC [ r`).
    None,
    /// The top and bottom margins as 0-based line numbers.
    Some(u16, u16),
}

impl Escape for SetTopBottomMargins {
    fn escape(&self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        match self {
            Self::None => {
                write!(w, "\x1B[r")
            }
            Self::Some(top, bottom) => {
                write!(w, "\x1B[{};{}r", top + 1, bottom + 1)
            }
        }
    }
}

/// The DEC short name for [`SetTopBottomMargins`].
pub type DECSTBM = SetTopBottomMargins;
