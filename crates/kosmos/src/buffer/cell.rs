use super::Grapheme;
use crate::{Cluster, IntoSource};
use ansi::{Style, Styled};
use maybe::Maybe;
use std::fmt::{Debug, Write, from_fn};
use std::marker::Destruct;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

// Compile-time size check
const _: () = assert!(size_of::<Cell>() == 16);

/// Cell
///
/// The fundamental frame buffer unit. It holds a grapheme cluster, its width, and a visual style.
#[derive(Copy, Hash)]
#[derive_const(Clone, Eq, PartialEq)]
pub struct Cell {
    /// The grapheme cluster displayed in this cell.
    ///
    /// 4 bytes: either inline UTF-8 or a arena offset (see [`Grapheme`]).
    pub grapheme: Grapheme,

    /// Visual style: text attributes, foreground and background colors.
    pub style: Style,
}

impl Cell {
    /// An empty cell — a plain space with default style.
    ///
    /// The grapheme is a literal `' '` so the presenter can emit cell bytes
    /// verbatim; [`Grapheme::EMPTY`] is reserved for continuation cells.
    /// This also makes `Cell::new(' ') == Cell::EMPTY` hold structurally,
    /// which buffer diffing and scroll detection rely on.
    pub const EMPTY: Self = Self {
        grapheme: Grapheme::SPACE,
        style: Style::None,
    };

    /// A continuation cell — the trailing slot of a wide grapheme.
    pub const CONTINUATION: Self = Self {
        grapheme: Grapheme::CONTINUATION,
        style: Style::None,
    };

    /// Alias for [`EMPTY`](Self::EMPTY).
    #[must_use]
    pub const fn empty() -> Self {
        Self::EMPTY
    }

    /// A cell holding one grapheme, unstyled.
    ///
    /// Context-free, so the source must be inlineable — a scalar, or an
    /// already-minted handle. For a cluster that needs an arena, mint the
    /// handle first (`Cell::new(arena.insert("e\u{0301}"))`).
    ///
    /// # Panics
    ///
    /// If the source holds more than one scalar. The condition is obvious at
    /// the call sites this exists for, where the source is a literal.
    #[inline]
    pub fn new(source: impl IntoSource) -> Self {
        Self {
            grapheme: Grapheme::inline(source),
            style: Style::None,
        }
    }

    /// An ASCII byte, in `const` — the const-capable half of
    /// [`new`](Self::new), since only ASCII classifies at compile time.
    ///
    /// # Panics
    ///
    /// If `b` is not ASCII — at compile time in a const context.
    #[inline]
    pub const fn from_ascii(b: u8) -> Self {
        Self {
            grapheme: Grapheme::from_ascii(b),
            style: Style::None,
        }
    }

    /// The cell's grapheme cluster handle.
    ///
    /// See [`Grapheme`] for the inline/extended encoding details. Use
    /// [`as_str`](Self::as_str) to resolve to a `&str`.
    #[inline]
    #[must_use]
    pub const fn grapheme(&self) -> Grapheme {
        self.grapheme
    }

    /// The display width of this cell's grapheme.
    ///
    /// Note: For continuation cells, this returns `0`.
    #[inline]
    #[must_use]
    pub const fn width(&self) -> usize {
        self.grapheme.display_width() as usize
    }

    /// The column width of this cell.
    ///
    /// Note: For continuation cells, this returns `1`.
    #[inline]
    #[must_use]
    pub const fn column_width(&self) -> usize {
        self.grapheme.column_width() as usize
    }

    /// Returns `true` if this cell's grapheme is stored inline.
    #[inline]
    pub const fn is_extended(&self) -> bool {
        self.grapheme.is_extended()
    }

    /// Returns `true` if this cell's grapheme is stored inline.
    #[inline]
    pub const fn is_inline(&self) -> bool {
        self.grapheme.is_inline()
    }

    /// Returns `true` if this is a continuation cell (width 0, empty grapheme).
    ///
    /// Continuation cells are the trailing positions of a wide character.
    /// They should be skipped by iterators and never independently styled.
    #[inline]
    #[must_use]
    pub const fn is_continuation(&self) -> bool {
        self.grapheme.is_continuation() && self.column_width() == 1
    }

    /// Returns `true` if this cell renders a space.
    ///
    /// It may still carry a style (e.g. a background) that must be painted.
    #[inline]
    #[must_use]
    pub const fn is_whitespace(&self) -> bool {
        self.grapheme.is_whitespace()
    }

    /// Returns `true` if this cell is completely empty — no glyph **and** no style.
    ///
    /// Use this to find the last drawable cell in a row (trim trailing blanks).
    /// An empty cell that carries a style (e.g., a background) must still be
    /// painted, so it is **not** empty by this definition.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.grapheme.is_whitespace() && self.style.is_empty()
    }

    pub fn set(&mut self, grapheme: Grapheme) -> &mut Self {
        self.grapheme = grapheme;
        self
    }

    /// Resolve the cell's grapheme to text **without** an arena.
    ///
    /// `None` for a cell holding an extended cluster — those need
    /// [`GraphemeContext::get`](crate::GraphemeContext::get). Use
    /// [`as_cluster_or`](Self::as_cluster_or) when a fallback will do.
    #[must_use]
    pub fn as_cluster(&self) -> Option<Cluster<'static>> {
        self.grapheme.as_cluster()
    }

    /// [`as_cluster`](Self::as_cluster), falling back to a space.
    #[must_use]
    pub fn as_cluster_or<'a>(&self, default: &'a str) -> Cluster<'a> {
        self.as_cluster().unwrap_or(Cluster::from_str(default))
    }

    pub fn as_char(&self) -> Option<char> {
        self.grapheme.as_char()
    }

    /// Reset this cell to default (empty space).
    ///
    /// Does **not** release arena storage — call
    /// [`release`](Self::release) first if needed.
    pub const fn clear(&mut self) {
        *self = Self::EMPTY;
    }
}
const impl Default for Cell {
    fn default() -> Self {
        Self::EMPTY
    }
}

const impl From<Cell> for Grapheme {
    fn from(value: Cell) -> Self {
        value.grapheme
    }
}

impl<I: IntoSource> From<I> for Cell {
    fn from(value: I) -> Self {
        Cell::new(value)
    }
}
impl Debug for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_whitespace() && self.style.is_empty() {
            return f.write_str("Cell::Empty");
        }

        let bg = self.style.background.maybe();
        let fg = self.style.foreground.maybe();
        let attr = self.style.attributes.maybe();

        let g = from_fn(|f| match self.grapheme.as_cluster() {
            Some(cluster) => f.write_str(&cluster),
            // No arena here — show the slot rather than nothing.
            None => write!(f, "{:?}", self.grapheme),
        });

        match (bg, fg, attr) {
            (Some(bg), Some(fg), attr) => {
                let mut debug = f.debug_struct("Cell");

                if !self.grapheme.is_empty() {
                    debug.field("grapheme", &g);
                }
                debug.field("background", &bg);
                debug.field("foreground", &fg);

                if attr.is_some() {
                    debug.field("attributes", &attr.unwrap());
                }

                debug.finish()
            }
            (bg, fg, attr) => {
                let mut debug = f.debug_tuple(if bg.is_some() {
                    "Cell::Background"
                } else if fg.is_some() {
                    "Cell::Foreground"
                } else if attr.is_some() {
                    "Cell::Attributes"
                } else {
                    "Cell"
                });

                if !self.grapheme.is_empty() {
                    debug.field(&g);
                }

                if bg.is_some() {
                    debug.field(&bg.unwrap());
                }

                if fg.is_some() {
                    debug.field(&fg.unwrap());
                }
                if attr.is_some() {
                    debug.field(&attr.unwrap());
                }

                debug.finish()
            }
        }
    }
}

const impl Styled for Cell {
    fn as_style(&self) -> Style {
        self.style
    }

    fn as_mut_style(&mut self) -> &mut Style {
        &mut self.style
    }
}

#[cfg(test)]
mod tests {
    use ansi::{Attribute, Color};

    use super::*;

    #[test]
    fn empty_cell() {
        let cell = Cell::EMPTY;
        assert!(cell.is_whitespace());
        assert_eq!(cell.width(), 1);
    }

    #[test]
    fn continuation_cell() {
        let cell = Cell::CONTINUATION;
        assert!(cell.is_continuation());
        assert_eq!(cell.width(), 0);
    }

    #[test]
    fn cell_from_char() {
        let cell = Cell::new('A').bold().foreground(Color::Rgb(255, 0, 0));
        assert!(!cell.is_whitespace());
        assert_eq!(cell.width(), 1);
        assert_eq!(cell.as_style().foreground, Color::Rgb(255, 0, 0));
        assert!(cell.as_style().attributes.contains(Attribute::Bold));

        assert_eq!(cell.as_char(), Some('A'));
    }

    #[test]
    fn cell_with_wide_char() {
        let cell = Cell::new('中');
        assert_eq!(cell.width(), 2);
    }

    #[test]
    fn cell_clear() {
        let cell_before = Cell::new('Z').foreground(Color::Index(1));
        let mut cell = cell_before;
        cell.clear();
        assert!(cell.is_whitespace());
        assert_eq!(cell, Cell::EMPTY);
    }
}
