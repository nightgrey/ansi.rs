use crate::{
    Cell, Classification, Grapheme, Graphemes, Input, IntoGraphemes, Source, TryGraphemes,
};
use ansi::Style;
use std::iter::FusedIterator;

/// Extension trait on `[Cell]` replacing the static `Cells` namespace.
pub trait CellsExt {
    /// Write sources left to right, one grapheme per column span.
    ///
    /// Takes sources rather than handles so the ordinary call site is
    /// `row.write("text", None)`. To render clusters that need an arena, hand it
    /// a [`Graphemes`](crate::Lossy) with a context attached — the context
    /// rides along with the sources, which is why there is no `ctx` parameter
    /// here:
    ///
    /// ```
    /// # use kosmos::{Arena, Cell, CellsExt, OnlySources};
    /// # let mut arena = Arena::new();
    /// let mut row = [Cell::EMPTY; 8];
    /// row.write("e\u{0301}!".segment().graphemes_context(&mut arena), None);
    ///
    /// ```
    ///
    /// A wide grapheme claims a continuation cell (styled the same way), and a
    /// control character claims nothing. Stops as soon as the row is exhausted,
    /// so text wider than the space is clipped; a grapheme straddling the edge
    /// is written with its continuation cell truncated. Returns the column span
    /// actually written, or `None` for an empty row.
    fn write(
        &mut self,
        graphemes: impl IntoGraphemes,
        style: impl Into<Option<Style>>,
    ) -> Option<usize>;
}

impl CellsExt for [Cell] {
    /// Writes `graphemes` into the slice one cluster per column span, padding
    /// a wide cluster with a styled [`Cell::CONTINUATION`] and applying `style`
    /// to both. Returns the number of columns claimed, or `None` when the slice
    /// is empty.
    #[inline]
    fn write(
        &mut self,
        graphemes: impl IntoGraphemes,
        style: impl Into<Option<Style>>,
    ) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        let style = style.into();

        Some(
            self.iter_mut()
                .zip(graphemes.graphemes().unwrap_or_replacement().columns())
                .map(|(cell, grapheme)| {
                    cell.set(grapheme);
                    if let Some(style) = style {
                        cell.style = style;
                    }
                })
                .count(),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, Context, SegmentationExt};
    use ansi::{Color, Styled};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    fn row<const N: usize>() -> [Cell; N] {
        [Cell::EMPTY; N]
    }

    #[test]
    fn text_writes_one_cell_per_cluster() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("abc".segment(), None), Some(3));
        assert_eq!(cells[0], Cell::from('a'));
        assert_eq!(cells[2], Cell::from('c'));
        assert_eq!(cells[3], Cell::EMPTY, "nothing beyond the text is touched");
    }

    #[test]
    fn a_wide_grapheme_takes_a_continuation_cell() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("中a".segment(), None), Some(3));
        assert_eq!(cells[0], Cell::from('中'));
        assert_eq!(cells[1], Cell::CONTINUATION);
        assert_eq!(cells[2], Cell::from('a'));
    }

    /// The row used to end at the first cluster needing an arena: `write`
    /// resolved handles with no context, so one family emoji silently lost
    /// everything after it. Now the context rides in with the sources.
    #[test]
    fn an_extended_cluster_neither_stops_the_row_nor_needs_a_parameter() {
        let mut arena = Arena::new();
        let mut cells = row::<8>();

        let written = cells.write(
            format!("a{FAMILY}b").segment().graphemes_with(&mut arena),
            None,
        );

        assert_eq!(written, Some(4), "1 + 2 + 1 columns");
        assert_eq!(arena.get(cells[1].grapheme).unwrap(), FAMILY);
        assert_eq!(cells[2], Cell::CONTINUATION);
        assert_eq!(cells[3], Cell::from('b'), "the tail survives the cluster");
    }

    #[test]
    fn without_a_context_a_cluster_becomes_the_replacement() {
        let mut cells = row::<8>();
        let text = format!("a{FAMILY}b");

        assert_eq!(
            cells.write(text.segment().graphemes().unwrap_or_replacement(), None),
            Some(3)
        );
        assert_eq!(cells[0], Cell::from('a'));
        assert_eq!(cells[1], Cell::new(Grapheme::REPLACEMENT));
        assert_eq!(
            cells[2],
            Cell::from('b'),
            "the tail is neither lost nor shifted away"
        );
    }

    #[test]
    fn controls_never_occupy_a_cell() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("a\x1b\nb".segment(), None), Some(2));
        assert_eq!(cells[1], Cell::from('b'));
    }

    #[test]
    fn writing_stops_at_the_end() {
        let mut cells = row::<3>();
        assert_eq!(cells.write("abcdefgh".segment(), None), Some(3));
        assert_eq!(cells[2], Cell::from('c'));
    }

    /// Any source shape, not just text — the point of taking `Sources`.
    #[test]
    fn every_source_shape_writes() {
        let mut cells = row::<8>();
        assert_eq!(cells.write(['a', 'b'], None), Some(2));
        assert_eq!(cells.write([Grapheme::SPACE], None), Some(1));
        assert_eq!(cells.write([("x")], None), Some(1));
        assert_eq!(cells.write("cd".chars().rev(), None), Some(2));
        assert_eq!(cells[0], Cell::from('d'), "the last write starts at 0");
    }

    #[test]
    fn a_style_applies_to_continuations_too() {
        let mut cells = row::<4>();
        let style = Style::None.background(Color::Red);
        cells.write("中".segment(), Some(style));

        assert_eq!(cells[0].style, style);
        assert_eq!(cells[1].style, style, "a half-styled wide cell would tear");
    }
}
