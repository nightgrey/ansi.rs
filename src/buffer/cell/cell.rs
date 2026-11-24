use crate::{Cluster, Grapheme};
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
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct Cell {
    /// The glyph displayed in this cell.
    ///
    /// 4 bytes: either a scalar or an arena slot (see [`Grapheme`]).
    pub grapheme: Grapheme,

    /// Visual style: text attributes, foreground and background colors.
    pub style: Style,
}

impl Cell {
    /// An empty cell — a plain space with default style.
    ///
    /// The grapheme is a literal `' '` so the presenter can emit cell bytes
    /// verbatim.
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

    /// A cell holding one glyph, unstyled.
    #[inline]
    pub const fn new(glyph: Grapheme) -> Self {
        Self {
            grapheme: glyph,
            style: Style::None,
        }
    }

    /// A cell holding one grapheme, unstyled.
    ///
    /// Context-free, so the source must need no arena — a scalar, or an
    /// already-minted handle. For a cluster that needs interning, mint the
    /// handle first (`Cell::from(arena.insert("e\u{0301}"))`).
    ///
    /// # Panics
    ///
    /// If the source holds more than one scalar and no arena minted it. Prefer
    /// [`From`](Self::from) at call sites where the source is a literal; reach
    /// for [`Cell::new`] when you already hold a handle.
    #[inline]
    #[track_caller]
    pub fn from_grapheme(grapheme: Grapheme) -> Self {
        Self::new(grapheme)
    }

    /// The display width of this cell's grapheme.
    #[inline]
    #[must_use]
    pub const fn display_width(&self) -> usize {
        self.grapheme.display_width() as usize
    }

    /// The display width of this cell's grapheme.
    #[inline]
    #[must_use]
    pub const fn column_width(&self) -> usize {
        self.grapheme.column_width() as usize
    }

    /// The column width of this cell.
    #[inline]
    #[must_use]
    pub const fn cells(&self) -> usize {
        self.grapheme.column_width() as usize
    }

    /// Returns `true` if this is a continuation cell
    #[inline]
    #[must_use]
    pub const fn is_continuation(&self) -> bool {
        self.grapheme.is_continuation() && self.cells() == 1
    }

    /// Returns `true` if this cell contains a whitespace.
    #[inline]
    #[must_use]
    pub const fn is_whitespace(&self) -> bool {
        self.grapheme.is_whitespace()
    }

    /// `true` when the cell paints nothing.
    ///
    /// Whitespace, control, continuation and combining glyphs all occupy a cell
    /// without drawing anything. Says nothing about the style — a styled blank
    /// still paints its background. (For "the *handle* carries no text", see
    /// [`Glyph::is_blank`](crate::Grapheme::is_blank).)
    #[inline]
    #[must_use]
    pub const fn is_vacant(self) -> bool {
        self.grapheme.category().is_blank()
    }

    /// Returns `true` if this cell is completely empty — no glyph **and** no style.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.grapheme.is_whitespace() && self.style.is_empty()
    }

    /// Replace the cell's glyph, keeping its style.
    pub fn set(&mut self, grapheme: Grapheme) -> &mut Self {
        self.grapheme = grapheme;
        self
    }

    /// Replace the cell's grapheme, keeping its style.
    pub fn with(mut self, grapheme: Grapheme) -> Self {
        self.set(grapheme);
        self
    }

    /// Replace the cell's glyph, keeping its style.
    pub fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
    /// Replace the cell's glyph from a grapheme, keeping its style.
    ///
    /// # Panics
    ///
    /// If the source needs an arena; see [`from_grapheme`](Self::from_grapheme).
    #[track_caller]
    pub fn set_grapheme(&mut self, grapheme: Grapheme) -> &mut Self {
        self.set(grapheme)
    }

    /// Make the cell a continuation cell.
    pub fn set_continuation(&mut self) -> &mut Self {
        *self = Cell::CONTINUATION;
        self
    }

    /// Make the cell a continuation cell.
    pub fn with_continuation(&mut self) -> &mut Self {
        self.set_continuation();
        self
    }

    /// Resolve the cell's glyph to text **without** an arena.
    ///
    /// `None` for a cell holding an interned cluster — those need
    /// [`Lookup::text`](crate::GraphemeContext::get). Use [`text_or`](Self::text_or)
    /// when a fallback will do.
    #[must_use]
    pub fn text(&self) -> Option<Cluster<'_>> {
        self.grapheme.as_glyph()
    }

    /// [`text`](Self::text), falling back to `default`.
    #[must_use]
    pub fn text_or<'a>(&self, default: &'a str) -> Cluster<'a> {
        match self.grapheme.as_glyph() {
            Some(text) => text,
            None => Cluster::from(default),
        }
    }

    /// The cell's scalar, if it holds exactly one and no interned cluster.
    ///
    /// `None` for wide cells, clusters, continuations, and anything that
    /// needs an arena to resolve.
    #[must_use]
    pub fn char(&self) -> Option<char> {
        self.grapheme.as_char()
    }

    /// Reset this cell to default (empty space).
    ///
    /// Does **not** release arena storage — the interned cluster stays in
    /// the arena (deduplicated by content) until the arena itself is cleared.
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

impl From<Grapheme> for Cell {
    fn from(value: Grapheme) -> Self {
        Cell::from_grapheme(value)
    }
}

impl From<char> for Cell {
    fn from(value: char) -> Self {
        Cell::from_grapheme(Grapheme::from(value))
    }
}

impl From<u8> for Cell {
    fn from(value: u8) -> Self {
        Cell::from_grapheme(Grapheme::from(value))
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

        let g = from_fn(|f| match self.grapheme.as_glyph() {
            Some(grapheme) => f.write_str(&grapheme),
            // No arena here — show the slot rather than nothing.
            None => write!(f, "{:?}", self.grapheme),
        });

        match (bg, fg, attr) {
            (Some(bg), Some(fg), attr) => {
                let mut debug = f.debug_struct("Cell");

                if !self.is_vacant() {
                    debug.field("glyph", &g);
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

                if !self.is_vacant() {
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
    fn style(&self) -> Style {
        self.style
    }

    fn style_mut(&mut self) -> &mut Style {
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
        assert_eq!(cell.display_width(), 1);
    }

    #[test]
    fn continuation_cell() {
        let cell = Cell::CONTINUATION;
        assert!(cell.is_continuation());
        assert_eq!(cell.display_width(), 0);
    }

    #[test]
    fn cell_from_char() {
        let cell = Cell::from('A').bold().foreground(Color::Rgb(255, 0, 0));
        assert!(!cell.is_whitespace());
        assert_eq!(cell.display_width(), 1);
        assert_eq!(cell.style().foreground, Color::Rgb(255, 0, 0));
        assert!(cell.style().attributes.contains(Attribute::Bold));

        assert_eq!(cell.char(), Some('A'));
    }

    #[test]
    fn cell_with_wide_char() {
        let cell = Cell::from('中');
        assert_eq!(cell.display_width(), 2);
    }

    #[test]
    fn cell_clear() {
        let cell_before = Cell::from('Z').foreground(Color::Index(1));
        let mut cell = cell_before;
        Cell::clear(&mut cell);
        assert!(cell.is_whitespace());
        assert_eq!(cell, Cell::EMPTY);
    }
}
