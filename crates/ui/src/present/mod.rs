//! presenter.rs — diff-based terminal buffer presentation.
//!
//! Pipeline (pure stages → one stateful encoder → bytes):
//!
//!   (prev, next)
//!     → detect_scroll     optional preprocessing: rewrite `prev`, emit Scroll
//!     → DirtySpans        pure iterator: (row, col-range) of changed cells
//!     → Coalesce          pure adapter: merge spans with gap ≤ max_gap
//!     → Commands          pure: spans → [MoveTo, Style, Text]
//!     → Encoder           stateful: commands → bytes (cursor + SGR tracking)
//!     → single write per frame, bracketed by synchronized output
//!
//! ── Assumed external API ────────────────────────────────────────────────
//! These are the "common representations" — build them or alias to your
//! ratatui/crossterm-flavored equivalents:
//!
//!   Buffer { width: u16, height: u16, content: Vec<Cell> }
//!     fn row(&self, y: u16) -> &[Cell]          // &content[y*w..(y+1)*w]
//!     fn empty(width: u16, height: u16) -> Self // filled with Cell::default()
//!
//!   Cell { grapheme: CompactString, style: Style }
//!     : Clone + Default + PartialEq + Hash
//!     fn is_continuation(&self) -> bool  // trailing cell of a wide glyph
//!     fn continuation() -> Self          // constructor for the above
//!
//!   Style { fg: Color, bg: Color, attributes: Attribute }
//!     : Copy + PartialEq + Default + Hash    (Default = Reset/Reset/empty)
//!
//!   Attribute: bitflags! (BOLD, DIM, ITALIC, UNDERLINED, BLINK, REVERSE,
//!                         HIDDEN, CROSSED_OUT) : Copy + Hash
//!
//!   Color: ratatui-style enum : Copy + PartialEq + Hash
//!     Reset, Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray,
//!     DarkGray, LightRed, LightGreen, LightYellow, LightBlue,
//!     LightMagenta, LightCyan, White, Indexed(u8), Rgb(u8, u8, u8)
//! ────────────────────────────────────────────────────────────────────────
//!
mod spans;
pub use spans::*;


mod commands;
pub use commands::*;

mod encoder;
pub use encoder::*;

mod presenter;
pub use presenter::*;

mod scroll_detection;
pub use scroll_detection::*;

#[cfg(test)]
mod tests {
    use ansi::{Attribute, Color, SelectGraphicRendition, Style};
    use crate::{Buffer, Cell, Grapheme, CellGrapheme};
    use super::*;

    // ── fixtures — adapt to your Cell/Style/Buffer impls ───────────────

    /// "ab cd" → row of single-width cells; '世' as a marker for
    /// wide-head + continuation would need a custom builder — done
    /// explicitly in the wide test below.
    fn row_of(s: &str) -> Vec<Cell> {
        s.chars().map(|c| Cell::new(c)).collect()
    }

    // tiny deterministic PRNG — no dep needed for the oracles
    struct XorShift(u64);
    impl XorShift {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
    }

    // ── stage 1 + 2 ─────────────────────────────────────────────────────

    #[test]
    fn dirty_spans_basic() {
        let prev = Buffer::from_grid(vec![row_of("abcde")]);
        let next = Buffer::from_grid(vec![row_of("aXcYe")]);
        let spans: Vec<_> = DirtySpans::new(&prev, &next).collect();
        assert_eq!(
            spans,
            vec![
                Span { row: 0, cols: 1..2 },
                Span { row: 0, cols: 3..4 },
            ]
        );
    }

    #[test]
    fn snap_covers_wide_pairs_in_both_buffers() {
        // prev: [a][世][cont][d]   next: [a][b][X][d]
        // Only col 2 differs naively — but prev's pair straddles 1..2,
        // so the span must snap back to col 1.
        let prev = Buffer::from_grid(vec![vec![
            Cell::new("a"),
            Cell::new("世"),
            Cell::CONTINUATION,
            Cell::new("d"),
        ]]);
        let next = Buffer::from_grid(vec![row_of("abXd")]);
        let spans: Vec<_> = DirtySpans::new(&prev, &next).collect();
        assert_eq!(spans, vec![Span { row: 0, cols: 1..3 }]);
    }

    #[test]
    fn coalesce_merges_small_gaps_only() {
        let spans = vec![
            Span { row: 0, cols: 0..2 },
            Span { row: 0, cols: 4..6 }, // gap 2
            Span { row: 0, cols: 9..10 }, // gap 3
            Span { row: 1, cols: 0..1 },  // different row
        ];
        let out: Vec<_> =
            Coalesce::new(spans.clone().into_iter(), 2).collect();
        assert_eq!(
            out,
            vec![
                Span { row: 0, cols: 0..6 },
                Span { row: 0, cols: 9..10 },
                Span { row: 1, cols: 0..1 },
            ]
        );
    }

    // ── stage 3 golden ──────────────────────────────────────────────────

    #[test]
    fn commands_golden() {
        // prev: "ab cd " → next: "aX c世" (世 wide at cols 4-5), X bold
        let prev = Buffer::from_grid(vec![row_of("ab cd ")]);
        let next = Buffer::from_grid(vec![vec![
            Cell::new("a"),
            Cell::new("X").with_attributes(Attribute::Bold),
            Cell::new(" "),
            Cell::new("c"),
            Cell::new("世"),
            Cell::CONTINUATION,
        ]]);

        let cmds: Vec<_> = Commands::new(
            &next,
            Coalesce::new(DirtySpans::new(&prev, &next), 1),
        )
            .collect();

        assert_eq!(
            cmds,
            vec![
                Command::MoveTo { y: 0, x: 1 },
                Command::Style(Style::Bold),
                Command::Grapheme { grapheme: Grapheme::new("X"), width: 1 },
                Command::MoveTo { y: 0, x: 4 },
                Command::Style(Style::default()),
                Command::Grapheme { grapheme: Grapheme::new("世"), width: 2 },
            ]
        );
    }

    // ── SGR oracle ──────────────────────────────────────────────────────

    /// Simulated terminal SGR state machine — including the
    /// 22-clears-both rule. The oracle doesn't care *how* the transition
    /// got there, only that it arrives; optimize cost freely.
    fn apply(mut style: Style, iter: impl IntoIterator<Item = SelectGraphicRendition>) -> Style {
        for sgr in iter.into_iter() {
            sgr.apply(&mut style);
        }
        style
    }

    fn rand_style(rng: &mut XorShift) -> Style {
        let colors = [
            Color::None,
            Color::Red,
            Color::BrightBlue,
            Color::Index(137),
            Color::Rgb(12, 200, 5),
        ];
        Style {
            attributes: Attribute::from_bits_truncated(rng.next() as u16),
            foreground: colors[(rng.next() % 5) as usize],
            background: colors[(rng.next() % 5) as usize],
        }
    }

    #[test]
    fn transition_reaches_target() {
        let mut rng = XorShift(0x5EED);
        for _ in 0..10_000 {
            let (from, to) = (rand_style(&mut rng), rand_style(&mut rng));
            assert_eq!(
                apply(from, [SelectGraphicRendition::Diff(from, to)]),
                to,
                "from {from:?} to {to:?}"
            );
        }
    }

    #[test]
    fn bold_off_keeps_dim_alive() {
        // the specific entanglement: BOLD|DIM → DIM must re-assert DIM
        let from = Style {
            attributes: Attribute::Bold | Attribute::Faint,
            ..Style::default()
        };
        let to =
            Style { attributes: Attribute::Faint, ..Style::default() };
        assert_eq!(apply(from, [SelectGraphicRendition::Diff(from, to)]), to);
    }

    // ── scroll ──────────────────────────────────────────────────────────

    #[test]
    fn scroll_detect_and_apply_roundtrip() {
        // 8 distinct rows; next = prev scrolled up by 2, two fresh rows
        // at the bottom.
        let mk = |i: usize| row_of(&format!("row{i}--"));
        let prev = Buffer::from_grid((0..8).map(mk));
        let mut next_rows: Vec<Vec<Cell>> = (2..8).map(mk).collect();
        next_rows.push(row_of("fresh1-"));
        next_rows.push(row_of("fresh2-"));
        let next = Buffer::from_grid(next_rows);

        let op = detect_scroll(&prev, &next).expect("scroll detected");
        assert_eq!(op.by, 2);
        assert_eq!((op.top, op.bottom), (0, 7));

        let mut model = prev.clone();
        op.apply_to(&mut model);

        // residue must be confined to the exposed rows
        let dirty_rows: std::collections::HashSet<u16> =
            DirtySpans::new(&model, &next).map(|s| s.row).collect();
        assert!(dirty_rows.iter().all(|&r| r >= 6), "{dirty_rows:?}");
    }

    #[test]
    fn blank_rows_do_not_hallucinate_scrolls() {
        let blank = || row_of("       ");
        let prev = Buffer::from_grid([
            row_of("headerA"),
            blank(),
            blank(),
            blank(),
            blank(),
            blank(),
        ]);
        let next = Buffer::from_grid(vec![
            row_of("headerB"),
            blank(),
            blank(),
            blank(),
            blank(),
            blank(),
        ]);
        assert_eq!(detect_scroll(&prev, &next), None);
    }

    // TODO(oracle): the end-to-end SimTerm test — grid + cursor + SGR
    // interpreting the ~8 sequences we emit (CUP/CUF/CUB/BS/\r\n/SU/SD +
    // SGR via `apply` above), fed multi-frame random sequences, asserting
    // term.grid() == frame after every present(). This is the one test
    // that catches encoder state *drift*, which no pure-stage test can
    // see. ~100 lines; worth every one.
}