//! Human-oriented debug view for [`Buffer`].
//!
//! [`Buffer::debug`] renders a legible picture of the grid instead of a
//! cell-per-cell dump. Every cell occupies a fixed 4-column pitch so the
//! grid stays aligned; runs of blank cells with the same style render as
//! open space without internal borders; fully-blank rows collapse into a
//! single `┆ … ┆` line with the row range in the gutter. Cell contents
//! carry their real SGR styling so a terminal shows them as they'd render,
//! and a directory below the grid lists every distinct style with the
//! regions it covers.
//!
//! ```text
//! Buffer 11×5
//! ┌───────────────────────────────────────────┐
//! │ H │ e │ l │ l │ o │   │ W │ o │ r │ l │ d │  0
//! │ x │                                       │  1
//! ┆                                           ┆  2..=3
//! │ 世    │ 界    │                           │  4
//! └───────────────────────────────────────────┘
//!
//! Styles
//!   Bold | Italic, Red on Rgb(255, 255, 255)  [0, 0..5]
//! ```
//!
//! Use [`plain`](BufferDebug::plain) to suppress the SGR bytes when
//! asserting on the text in tests, and [`arena`](BufferDebug::with_arena) to
//! resolve extended graphemes.

use crate::{Arena, Buffer, Cell, Cluster, Grapheme, GraphemeContext};
use ansi::{Fmt, SelectGraphicRendition, Style, Styled};
use maybe::Maybe;
use similar::DiffableStr;
use std::fmt::{self, Debug, Display, Formatter, Write as _};
use std::ops::Range;
use unicode_width::UnicodeWidthStr;

const RESET: &str = "\x1b[0m";
const MAX_REGIONS: usize = 8;
/// Columns per buffer cell: 3 of content + 1 border.
const PITCH: usize = 4;

const SEPARATOR: char = '│';

impl Buffer {
    /// A compact, human-oriented view of the buffer: one line per cell, with a
    /// style legend below the grid.
    #[must_use]
    pub fn debug(&self) -> BufferDebug<'_> {
        BufferDebug {
            buffer: self,
            arena: None,
            color: true,
        }
    }
}

pub struct BufferDebug<'a> {
    buffer: &'a Buffer,
    arena: Option<&'a Arena>,
    color: bool,
}

impl<'a> BufferDebug<'a> {
    /// Resolve extended graphemes through `arena`. Without one they render
    /// as `�`; inline graphemes (≤4 bytes) never need it.
    #[must_use]
    pub fn with_arena(mut self, arena: &'a Arena) -> Self {
        self.arena = Some(arena);
        self
    }

    /// Suppress SGR styling — for asserting on the text in tests or for
    /// sinks that don't render escapes.
    #[must_use]
    pub fn plain(mut self) -> Self {
        self.color = false;
        self
    }

    /// Cells sit on a fixed [`PITCH`]. Blank runs of one style render as
    /// open space — no internal borders — so styled spans read as bars and
    /// emptiness reads as emptiness; borders reappear at every style or
    /// content boundary.
    fn render_row(&self, y: u16, row: &[Cell], directory: &mut Directory) -> Line {
        let mut text = String::from("│");
        for run in runs(row) {
            let grapheme = match self.arena {
                Some(arena) => arena.get_or(run.glyph, "�"),
                // Without an arena only inline handles resolve; an extended
                // one has no text to show here.
                None => run.glyph.as_glyph().unwrap_or(Cluster::from("�")),
            };
            let styled = !run.style.is_none();
            if styled {
                directory.record(run.style, y, run.x.clone());
            }
            let sgr = |text: &mut String| {
                if styled && self.color {
                    let _ = text.write_escape(SelectGraphicRendition::Diff(Style::None, run.style));
                }
            };
            let reset = |text: &mut String| {
                if styled && self.color {
                    text.push_str(RESET);
                }
            };

            let cells = (run.x.end - run.x.start) as usize;
            if grapheme == " " {
                sgr(&mut text);
                text.push_str(&" ".repeat(PITCH * cells - 1));
                reset(&mut text);
            } else {
                // buffer cells per cluster (wide graphemes span several)
                let per = cells / run.count as usize;
                let pad = (PITCH * per - 1).saturating_sub(1 + grapheme.width());
                for i in 0..run.count {
                    if i > 0 {
                        text.push(SEPARATOR);
                    }
                    sgr(&mut text);
                    let _ = write!(text, " {grapheme}{}", " ".repeat(pad));
                    reset(&mut text);
                }
            }
            text.push(SEPARATOR);
        }
        Line {
            text,
            gutter: format!("{y}"),
        }
    }
}

impl Display for BufferDebug<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let buffer = self.buffer;
        writeln!(f, "Buffer {}×{}", buffer.width(), buffer.height())?;
        if buffer.width() == 0 || buffer.height() == 0 {
            return Ok(());
        }

        let mut directory = Directory::default();
        let mut lines = Vec::new();
        let blank = |y: u16| {
            unsafe { buffer.row_unchecked(y) }
                .iter()
                .all(|c| *c == Cell::EMPTY)
        };
        let inner = PITCH * buffer.width() as usize - 1;

        let mut y = 0;
        while y < buffer.height() {
            if blank(y) {
                let start = y;
                while y + 1 < buffer.height() && blank(y + 1) {
                    y += 1;
                }
                lines.push(Line {
                    text: format!("┆{}┆", " ".repeat(inner)),
                    gutter: if start == y {
                        format!("{y}")
                    } else {
                        format!("{start}..={y}")
                    },
                });
            } else {
                lines.push(self.render_row(y, unsafe { buffer.row_unchecked(y) }, &mut directory));
            }
            y += 1;
        }

        writeln!(f, "┌{}┐", "─".repeat(inner))?;
        for line in &lines {
            writeln!(f, "{}  {}", line.text, line.gutter)?;
        }
        writeln!(f, "└{}┘", "─".repeat(inner))?;

        if directory.entries.is_empty() {
            return Ok(());
        }
        writeln!(f)?;
        if self.color {
            f.write_escape(SelectGraphicRendition::Set(Style::Bold))?;
            writeln!(f, "Styles{RESET}")?;
        } else {
            writeln!(f, "Styles")?;
        }
        for (style, regions) in &directory.entries {
            write!(f, "- ")?;
            if self.color {
                Fmt::write_escape(f, SelectGraphicRendition::Diff(Style::None, *style))?;
                write!(f, "{}{RESET} ", style_summary(style))?;
            } else {
                write!(f, "{} ", style_summary(style))?;
            }

            let merged = merge_regions(regions);
            for region in merged.iter().take(MAX_REGIONS) {
                write!(f, " {} ", format_region(region, buffer.width()))?;
            }
            if merged.len() > MAX_REGIONS {
                write!(f, "+{} more", merged.len() - MAX_REGIONS)?;
            }

            writeln!(f)?;
        }
        Ok(())
    }
}

impl Debug for BufferDebug<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(self, f)
    }
}

/// One rendered grid line and the row-index gutter shown to its right.
struct Line {
    text: String,
    gutter: String,
}

/// A maximal run of identical cells (same grapheme, same style). Wide
/// graphemes absorb their continuation cells, so `x` spans head +
/// continuations while `count` counts clusters.
struct Run {
    glyph: Grapheme,
    style: Style,
    count: u16,
    x: Range<u16>,
}

fn runs(row: &[Cell]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (x, cell) in row.iter().enumerate() {
        let x = x as u16;
        if cell.is_continuation() {
            if let Some(run) = runs.last_mut() {
                run.x.end = x + 1;
            }
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.glyph == cell.grapheme && run.style == cell.style() => {
                run.count += 1;
                run.x.end = x + 1;
            }
            _ => runs.push(Run {
                glyph: cell.grapheme,
                style: cell.style(),
                count: 1,
                x: x..x + 1,
            }),
        }
    }
    runs
}

/// Distinct styles in order of first appearance, each with the cell ranges
/// it covers. Horizontally adjacent ranges merge on record; vertical merges
/// happen at print time in [`merge_regions`].
#[derive(Default)]
struct Directory {
    entries: Vec<(Style, Vec<(u16, Range<u16>)>)>,
}

impl Directory {
    fn record(&mut self, style: Style, y: u16, x: Range<u16>) {
        let ranges = if let Some((_, ranges)) = self.entries.iter_mut().find(|(s, _)| *s == style) {
            ranges
        } else {
            self.entries.push((style, Vec::new()));
            &mut self.entries.last_mut().unwrap().1
        };
        match ranges.last_mut() {
            Some((py, px)) if *py == y && px.end == x.start => px.end = x.end,
            _ => ranges.push((y, x)),
        }
    }
}

/// Collapse per-row ranges into rectangles: consecutive rows covering the
/// same x-range become one `(y0, y1, x)` region.
fn merge_regions(ranges: &[(u16, Range<u16>)]) -> Vec<(u16, u16, Range<u16>)> {
    let mut out: Vec<(u16, u16, Range<u16>)> = Vec::new();
    for (y, x) in ranges {
        match out.iter_mut().find(|(_, y1, px)| px == x && y1 + 1 == *y) {
            Some(region) => region.1 = *y,
            None => out.push((*y, *y, x.clone())),
        }
    }
    out
}

fn format_region((y0, y1, x): &(u16, u16, Range<u16>), width: u16) -> String {
    let ys = if y0 == y1 {
        format!("{y0}")
    } else {
        format!("{y0}..={y1}")
    };
    let xs = if x.start == 0 && x.end == width {
        "..".into()
    } else {
        format!("{}..{}", x.start, x.end)
    };
    format!("[{ys}, {xs}]")
}

/// One-line human summary of a [`Style`]: `Bold | Italic, Red on Rgb(255,
/// 255, 255)` — attributes first, then `fg on bg` with absent parts omitted.
#[must_use]
pub fn style_summary(style: &Style) -> String {
    if style.is_none() {
        return "default".into();
    }
    // `Color`'s Display double-prefixes Rgb/Index ("Color::Color::Rgb(…)"
    // — enum-level format wraps the variant-level one), so strip repeatedly.
    let mut out = String::new();
    if style.attributes.is_some() {
        out.push_str(&style.attributes.to_string());
    }
    if style.is_colored() {
        if !out.is_empty() {
            out.push_str(", ");
        }
        match (style.foreground.is_some(), style.background.is_some()) {
            (true, true) => {
                let _ = write!(out, "{} on {}", style.foreground, style.background);
            }
            (true, false) => out.push_str(&style.foreground.to_string()),
            (false, true) => {
                let _ = write!(out, "on {}", style.background);
            }
            (false, false) => unreachable!(),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ansi::{Attribute, Color};

    fn row(s: &str) -> Vec<Cell> {
        s.chars().map(|c| Cell::from(c)).collect()
    }

    #[test]
    fn rle_blank_row_compaction_and_gutter() {
        let mut tail = vec![Cell::EMPTY; 5];
        tail[0] = Cell::from('x');
        let buf = Buffer::from_cells([
            row("Hello"),
            vec![Cell::EMPTY; 5],
            vec![Cell::EMPTY; 5],
            tail,
        ]);
        let expected = "\
Buffer 5×4
┌───────────────────┐
│ H │ e │ l │ l │ o │  0
┆                   ┆  1..=2
│ x │               │  3
└───────────────────┘
";
        assert_eq!(buf.debug().plain().to_string(), expected);
    }

    #[test]
    fn styles_directory_merges_regions() {
        let styled = Style {
            attributes: Attribute::Bold,
            foreground: Color::Red,
            background: Color::None,
        };
        let buf = Buffer::from_cells([
            vec![
                Cell::from('a').cloned_from(styled),
                Cell::from('b').cloned_from(styled),
            ],
            vec![
                Cell::from('c').cloned_from(styled),
                Cell::from('d').cloned_from(styled),
            ],
            row("ef"),
        ]);
        let out = buf.debug().plain().to_string();
        // adjacent runs merge horizontally, equal rows merge vertically
        assert!(out.contains("Bold, Red  [0..=1, ..]"), "{out}");
        assert!(
            !out.contains('\x1b'),
            "plain mode must not emit SGR:\n{out}"
        );
    }

    #[test]
    fn colored_view_styles_the_cells() {
        let buf = Buffer::from_cells([vec![
            Cell::from('a').foreground(Color::Red),
            Cell::from('b'),
        ]]);
        let out = buf.debug().to_string();
        assert!(out.contains("\x1b["), "cells must carry real SGR:\n{out:?}");
        assert!(out.contains(RESET), "styles must be reset:\n{out:?}");
    }

    #[test]
    fn wide_graphemes_absorb_continuations() {
        let buf = Buffer::from_cells([vec![
            Cell::from('a'),
            Cell::from('世'),
            Cell::CONTINUATION,
            Cell::from('b'),
        ]]);
        let out = buf.debug().plain().to_string();
        assert!(out.contains("│ a │ 世    │ b │"), "{out}");
    }

    #[test]
    fn styled_blank_run_is_visible() {
        // sketch line 2: styled-but-empty cells still show as a run and
        // land in the directory
        let bg = Style {
            attributes: Attribute::None,
            foreground: Color::None,
            background: Color::Red,
        };
        let mut cells = vec![Cell::EMPTY.cloned_from(bg); 4];
        cells.push(Cell::from('x'));
        let buf = Buffer::from_cells([cells]);
        let out = buf.debug().plain().to_string();
        // the styled blank run is open space; borders resume at the style
        // boundary before 'x'
        assert!(out.contains("│               │ x │"), "{out}");
        assert!(out.contains("on Red  [0, 0..4]"), "{out}");
    }
}
