use crate::{Classification, Cluster, Grapheme, IntoGrapheme};
use ansi::{PartialStyle, Style, Styled};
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
    pub const fn new<T: [const] Into<Grapheme>>(grapheme: T) -> Self {
        Cell {
            grapheme: grapheme.into(),
            style: Style::None,
        }
    }

    #[inline]
    #[track_caller]
    pub const fn from_grapheme<T: [const] Into<Grapheme>>(grapheme: T) -> Self {
        Cell {
            grapheme: grapheme.into(),
            style: Style::None,
        }
    }

    #[inline]
    #[track_caller]
    pub const fn from_style<T: [const] Into<Style>>(style: T) -> Self {
        Cell {
            grapheme: Grapheme::EMPTY,
            style: style.into(),
        }
    }

    /// Replace the cell's glyph, keeping its style.
    pub fn set(&mut self, grapheme: impl IntoGrapheme) -> &mut Self {
        self.grapheme = grapheme.grapheme().unwrap_or(Grapheme::REPLACEMENT);
        self
    }

    /// Replace the cell's grapheme, keeping its style.
    pub fn with(mut self, grapheme: impl IntoGrapheme) -> Self {
        self.set(grapheme);
        self
    }

    /// Replace the cell's style
    pub fn set_style(&mut self, style: Style) -> &mut Self {
        self.style = style;
        self
    }

    /// Replace the cell's style
    pub fn with_style(mut self, style: Style) -> Self {
        self.set_style(style);
        self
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

    /// Make the cell a space cell.
    pub fn set_space(&mut self) -> &mut Self {
        *self = Cell::EMPTY;
        self
    }

    /// Make the cell a space cell.
    pub fn with_space(&mut self) -> &mut Self {
        self.set_space();
        self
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

    /// Returns `true` if this is a continuation cell
    #[inline]
    #[must_use]
    pub const fn is_continuation(&self) -> bool {
        self.grapheme.is_continuation()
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
    /// still paints its background.
    #[inline]
    #[must_use]
    pub const fn is_blank(self) -> bool {
        self.grapheme.is_blank()
    }

    /// Returns `true` if this cell does neither have a visible glyph nor any style.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        (self.grapheme.is_blank()) && self.style.is_empty()
    }

    /// Resolve the cell's glyph to text **without** an arena.
    ///
    /// `None` for a cell holding an interned cluster — those need
    /// [`Lookup::text`](crate::Context::get). Use [`text_or`](Self::cluster_or)
    /// when a fallback will do.
    #[must_use]
    pub fn cluster(&self) -> Option<Cluster<'_>> {
        self.grapheme.as_cluster()
    }

    /// [`text`](Self::cluster), falling back to `default`.
    #[must_use]
    pub fn cluster_or<'a>(&self, default: &'a str) -> Cluster<'a> {
        match self.grapheme.as_cluster() {
            Some(text) => text,
            None => Cluster::from(default),
        }
    }

    /// The cell's scalar, if it holds exactly one and no interned cluster.
    ///
    /// `None` for wide cells, clusters, continuations, and anything that
    /// needs an arena to resolve.
    #[must_use]
    pub fn as_char(&self) -> Option<char> {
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

impl From<char> for Cell {
    fn from(value: char) -> Self {
        Cell::new((value))
    }
}

const impl From<u8> for Cell {
    fn from(value: u8) -> Self {
        Cell::new((value))
    }
}

const impl From<Grapheme> for Cell {
    fn from(value: Grapheme) -> Self {
        Cell::new(value)
    }
}

const impl From<Style> for Cell {
    fn from(value: Style) -> Self {
        Cell::from_style(value)
    }
}

const impl From<PartialStyle> for Cell {
    fn from(value: PartialStyle) -> Self {
        Cell::from_style(value)
    }
}

const impl From<Cell> for Grapheme {
    fn from(value: Cell) -> Self {
        value.grapheme
    }
}

const impl From<Cell> for Style {
    fn from(value: Cell) -> Self {
        value.style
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
            Some(grapheme) => f.write_str(&grapheme),
            // No arena here — show the slot rather than nothing.
            None => write!(f, "{:?}", self.grapheme),
        });

        match (bg, fg, attr) {
            (Some(bg), Some(fg), attr) => {
                let mut debug = f.debug_struct("Cell");

                if !self.is_blank() {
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

                if !self.is_blank() {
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
    fn style(&self) -> &Style {
        &self.style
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

        assert_eq!(cell.as_char(), Some('A'));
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
