use super::{Grapheme, Graphemes};
use crate::{Extended, ExtendedSource, ExtendedSourceWidth, GraphemesError, InlineSource, InlineSourceWidth, Source, SourceWidth};
use ansi::{Style, Styled};
use maybe::Maybe;
use std::fmt::{Debug, from_fn};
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
    grapheme: Grapheme,

    /// Display width of this cell's grapheme.
    ///
    /// - `1` for ASCII and most single-width characters
    /// - `2` for CJK ideographs, fullwidth forms, and most emoji
    /// - `0` for continuation cells (no grapheme)
    ///
    /// Wide characters (width 2) occupy this cell and the next cell to the
    /// right, which should be a "continuation" cell with an empty grapheme.
    width: u8,

    /// Visual style: text attributes, foreground and background colors.
    style: Style,
}

impl Cell {
    /// An empty cell — a plain space with default style.
    ///
    /// The grapheme is a literal `' '` so the presenter can emit cell bytes
    /// verbatim; [`Grapheme::EMPTY`] is reserved for continuation cells.
    /// This also makes `Cell::new(' ') == Cell::EMPTY` hold structurally,
    /// which buffer diffing and scroll detection rely on.
    pub const EMPTY: Self = Self {
        grapheme: Grapheme::inline(' '),
        width: 1,
        style: Style::None,
    };

    /// A continuation cell — the trailing slot of a wide grapheme.
    pub const CONTINUATION: Self = Self {
        grapheme: Grapheme::EMPTY,
        width: 0,
        style: Style::None,
    };

    /// Alias for [`EMPTY`](Self::EMPTY).
    #[must_use]
    pub const fn empty() -> Self {
        Self::EMPTY
    }
    #[inline]
    pub fn try_new<T: SourceWidth>(value: T) -> Result<Self, GraphemesError> {
        let width = value.source_width().unwrap_or(1);
        Self::try_new_measured(value, width)
    }

    #[inline]
    pub const fn try_new_measured<T: [const] Source>(value: T, width: usize) -> Result<Self, GraphemesError> {
        Ok(Self {
            grapheme: Grapheme::try_new(value)?,
            width: width as u8,
            style: Style::None,
        })
    }

    #[inline]
    pub fn new<T: SourceWidth>(value: T) -> Self {
        Self::try_new(value).unwrap()
    }

    #[inline]
    pub const fn new_measured<T: [const] Source>(value: T, width: usize) -> Self {
        Self {
            grapheme: Grapheme::new(value),
            width: width as u8,
            style: Style::None,
        }
    }

    #[inline]
    pub fn try_inline<T: InlineSourceWidth>(value: T) -> Result<Self, GraphemesError> {
        Self::try_new(value)
    }

    #[inline]
    pub const fn try_inline_measured<T: [const] InlineSource>(value: T, width: usize) -> Result<Self, GraphemesError> {
        Ok(Self {
            grapheme:Grapheme::try_inline(value)?,
            width: width as u8,
            style: Style::None,
        })
    }

    #[inline]
    pub fn inline<T: InlineSourceWidth>(value: T) -> Self {
        Self::new(value)
    }

    #[inline]
    pub fn inline_measured<T: InlineSourceWidth>(value: T, width: usize) -> Self {
        Self::try_inline_measured(value, width).unwrap()
    }

    #[inline]
    pub fn try_extended<T: ExtendedSourceWidth>(value: T) -> Result<Self, GraphemesError> {
        Self::try_new(value)
    }

    #[inline]
    pub fn try_extended_measured<T: ExtendedSource>(value: T, width: usize) -> Result<Self, GraphemesError> {
        Self::try_new_measured(value, width)
    }

    #[inline]
    pub fn extended<T: ExtendedSourceWidth>(value: T) -> Self {
        Self::try_extended(value).unwrap()
    }

    #[inline]
    pub fn extended_measured<T: ExtendedSourceWidth>(value: T, width: usize) -> Self {
        Self::try_extended_measured(value, width).unwrap()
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
    pub const fn display_width(&self) -> usize {
        self.width as usize
    }

    /// The column width of this cell.
    ///
    /// Note: For continuation cells, this returns `1`.
    #[inline]
    #[must_use]
    pub const fn column_width(&self) -> usize {
        self.width.max(1) as usize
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
        self.grapheme == Self::CONTINUATION.grapheme && self.width == Self::CONTINUATION.width
    }

    /// Returns `true` if this cell renders a space.
    ///
    /// It may still carry a style (e.g. a background) that must be painted.
    #[inline]
    #[must_use]
    pub const fn is_blank(&self) -> bool {
        self.grapheme == Self::EMPTY.grapheme && self.width == Self::EMPTY.width
    }

    /// Returns `true` if this cell is completely empty — no glyph **and** no style.
    ///
    /// Use this to find the last drawable cell in a row (trim trailing blanks).
    /// An empty cell that carries a style (e.g., a background) must still be
    /// painted, so it is **not** empty by this definition.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.is_blank() && self.style.is_empty()
    }

    /// Replace the grapheme and width in-place.
    pub fn set(&mut self, grapheme: impl Source, width: usize) -> &mut Self {
        self.grapheme = grapheme.into();
        self.width = width as u8;
        self
    }

    // /// Create a new cell with the given grapheme and width (builder pattern).
    // pub fn with(mut self, grapheme: impl Source, width: usize) -> Self {
    //     self.set(grapheme, width);
    //     self
    // }

    /// Resolve the cell's grapheme to a `&str`.
    ///
    /// Empty cells yield `" "` (a single space). Inline graphemes read
    /// zero-copy from the cell; extended graphemes borrow from `arena`.
    #[must_use]
    pub fn as_str<'a>(&'a self, graphemes: &'a Graphemes) -> &'a str {
        self.grapheme.as_str_or(graphemes, " ")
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

impl Debug for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_blank() && self.style.is_empty() {
            return f.write_str("Cell::Empty");
        }

        let bg = self.style.background.maybe();
        let fg = self.style.foreground.maybe();
        let attr = self.style.attributes.maybe();
        let grapheme = (!self.grapheme.is_empty()).then_some(self.grapheme);

        let g = from_fn(|f| match grapheme.or(Some(Grapheme::EMPTY)) {
            Some(grapheme) if grapheme.is_inline() => f.write_str(grapheme.as_inline_str()),
            Some(grapheme) if grapheme.is_extended() => {
                write!(f, "Offset")
            }
            _ => unreachable!(),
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
        assert!(cell.is_blank());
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
        let cell = Cell::new('A').bold().foreground(Color::Rgb(255, 0, 0));
        assert!(!cell.is_blank());
        assert_eq!(cell.display_width(), 1);
        assert_eq!(cell.style().foreground, Color::Rgb(255, 0, 0));
        assert!(cell.style().attributes.contains(Attribute::Bold));

        let arena = Graphemes::new();
        assert_eq!(cell.as_str(&arena), "A");
    }

    #[test]
    fn cell_with_wide_char() {
        let cell = Cell::new('中');
        assert_eq!(cell.display_width(), 2);
    }

    #[test]
    fn cell_clear() {
        let cell_before = Cell::new('Z').foreground(Color::Index(1));
        let mut cell = cell_before;
        cell.clear();
        assert!(cell.is_blank());
        assert_eq!(cell, Cell::EMPTY);
    }
}
