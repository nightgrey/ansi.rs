use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The canonical cell-width policy, shared by measurement and paint:
/// a tab advances to the next tab stop from `col`, clusters containing a
/// control character advance nothing, everything else is its Unicode width.
pub trait CellWidth {
    fn cell_width(&self, col: u16, tab_width: u16) -> u16;
}

impl CellWidth for str {
    fn cell_width(&self, col: u16, tab_width: u16) -> u16 {
        if self == "\t" {
            if tab_width == 0 {
                return 0;
            }
            return tab_width - col % tab_width;
        }

        if self.contains(char::is_control) {
            return 0;
        }

        UnicodeWidthStr::width(self) as u16
    }
}

impl CellWidth for char {
    fn cell_width(&self, col: u16, tab_width: u16) -> u16 {
        if *self == '\t' {
            if tab_width == 0 {
                return 0;
            }
            return tab_width - col % tab_width;
        }

        if self.is_control() {
            return 0;
        }

        UnicodeWidthChar::width(*self).unwrap_or(1) as u16
    }
}
