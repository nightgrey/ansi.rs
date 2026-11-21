use crate::{Cell, Columns, Grapheme, GraphemeSource, GraphemeSources};
use ansi::Style;
use std::iter::FusedIterator;

/// Extension trait on `[Cell]` replacing the static `Cells` namespace.
pub trait CellsExt {
    /// Write sources left to right, one grapheme per column span.
    ///
    /// Takes sources rather than handles so the ordinary call site is
    /// `row.write("text", None)`. To render clusters that need an arena, hand it
    /// a [`Glyphs`](crate::Graphemes) with a context attached — the context
    /// rides along with the sources, which is why there is no `ctx` parameter
    /// here:
    ///
    /// ```
    /// # use kosmos::{Arena, Cell, CellsExt, GraphemeSources};
    /// # let mut arena = Arena::new();
    /// let mut row = [Cell::EMPTY; 8];
    /// row.write("e\u{0301}!".with_arena(&mut arena), None);
    /// ```
    ///
    /// Stops as soon as the row is exhausted, so text wider than the space is
    /// clipped; a grapheme straddling the edge is written with its continuation
    /// cells truncated. Returns the column span actually written, or `None`
    /// for an empty row.
    fn write(
        &mut self,
        graphemes: impl GraphemeSources,
        style: impl Into<Option<Style>>,
    ) -> Option<usize>;

    /// Write a single source at the start of the slice, filling its
    /// continuation cells.
    ///
    /// Returns the column span it claimed, or `None` if the row is empty.
    /// Clipping mid-grapheme writes as many continuation cells as fit.
    fn put(
        &mut self,
        grapheme: impl GraphemeSource,
        style: impl Into<Option<Style>>,
    ) -> Option<usize>;
}

impl CellsExt for [Cell] {
    #[inline]
    fn write(
        &mut self,
        graphemes: impl GraphemeSources,
        style: impl Into<Option<Style>>,
    ) -> Option<usize> {
        let style = style.into();
        if self.is_empty() {
            return None;
        }

        let mut count = 0;
        for (pos, grapheme) in Columns::new(graphemes).enumerate() {
            if pos >= self.len() {
                break;
            }
            let cell: &mut Cell = (&mut self[pos]);
            cell.set(grapheme);

            if let Some(style) = style {
                cell.style = style;
            }

            count = pos + 1;
        }
        Some(count)
    }

    fn put(&mut self, grapheme: impl GraphemeSource, style: impl Into<Option<Style>>) -> Option<usize> {
        let style = style.into();

        if self.is_empty() {
            return None;
        }

        let mut count = 0;
        for (pos, grapheme) in grapheme.columns().enumerate() {
            let idx = pos as usize;
            if idx >= self.len() {
                break; // clip mid-grapheme, same as today
            }

            let cell: &mut Cell = (&mut self[idx]);
            cell.set(grapheme); // must agree with set_continuation()
            if let Some(style) = style {
                cell.style = style;
            }
            count = idx + 1;
        }
        Some(count)
    }
}

impl<'a, I: Iterator<Item = &'a mut Cell> + ExactSizeIterator> CellsExt for I {
    #[inline]
    fn write(
        &mut self,
        sources: impl GraphemeSources,
        style: impl Into<Option<Style>>,
    ) -> Option<usize> {
        if self.is_empty() {
            return None;
        }

        let style = style.into();
        let mut count = 0;

        for (grapheme, cell) in Columns::new(sources).zip(self) {
            cell.set(grapheme);
            if let Some(style) = style {
                cell.style = style;
            }

            count + 1;
        }

        Some(count)
    }

    #[inline]
    fn put(&mut self, grapheme: impl GraphemeSource, style: impl Into<Option<Style>>) -> Option<usize> {
        if self.is_empty() {
            return None;
        }

        let style = style.into();
        let mut count = 0;

        for (cell, grapheme) in self.zip(grapheme.columns()) {
            cell.set(grapheme);
            if let Some(style) = style {
                cell.style = style;
            }

            count + 1;
        }
        Some(count)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arena, GraphemeContext, Sourced};
    use ansi::{Color, Styled};

    const FAMILY: &str = "👨\u{200D}👩\u{200D}👧";

    fn row<const N: usize>() -> [Cell; N] {
        [Cell::EMPTY; N]
    }

    #[test]
    fn text_writes_one_cell_per_cluster() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("abc".graphemes(), None), Some(3));
        assert_eq!(cells[0], Cell::from('a'));
        assert_eq!(cells[2], Cell::from('c'));
        assert_eq!(cells[3], Cell::EMPTY, "nothing beyond the text is touched");
    }

    #[test]
    fn a_wide_grapheme_takes_a_continuation_cell() {
        let mut cells = row::<8>();
        assert_eq!(cells.write("中a".graphemes(), None), Some(3));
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

        let text = format!("a{FAMILY}b");
        let written = cells.write(text.with_arena(&mut arena), None);

        assert_eq!(written, Some(4), "1 + 2 + 1 columns");
        assert_eq!(arena.get(cells[1].grapheme).unwrap(), FAMILY);
        assert_eq!(cells[2], Cell::CONTINUATION);
        assert_eq!(cells[3], Cell::from('b'), "the tail survives the cluster");
    }

    /// Without a context the cluster is *replaced*, not dropped: one cell in,
    /// one cell out, so the text after it keeps its place in the row. (The
    /// replacement is one column wide where the family was two, so this holds
    /// the cell order, not the exact column of everything downstream.)
    #[test]
    fn without_a_context_a_cluster_becomes_the_replacement() {
        let mut cells = row::<8>();
        let text = format!("a{FAMILY}b");

        assert_eq!(cells.write(text.graphemes(), None), Some(3));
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
        assert_eq!(cells.write("a\x1b\nb".graphemes(), None), Some(2));
        assert_eq!(cells[1], Cell::from('b'));
    }

    #[test]
    fn writing_stops_at_the_end_of_the_row() {
        let mut cells = row::<3>();
        assert_eq!(cells.write("abcdef".graphemes(), None), Some(3));
        assert_eq!(cells[2], Cell::from('c'));
    }

    /// Any source shape, not just text — the point of taking `Sources`.
    #[test]
    fn every_source_shape_writes() {
        let mut cells = row::<8>();
        assert_eq!(cells.write(['a', 'b'].graphemes(), None), Some(2));
        assert_eq!(cells.put(Grapheme::SPACE, None), Some(1));
        assert_eq!(cells.write(vec![String::from("x")], None), Some(1));
        assert_eq!(cells.write(Sourced("cd".chars().rev()), None), Some(2));
        assert_eq!(cells[0], Cell::from('d'), "the last write starts at 0");
    }

    #[test]
    fn a_style_applies_to_continuations_too() {
        let mut cells = row::<4>();
        let style = Style::None.background(Color::Red);
        cells.write("中", Some(style));

        assert_eq!(cells[0].style, style);
        assert_eq!(cells[1].style, style, "a half-styled wide cell would tear");
    }
}
