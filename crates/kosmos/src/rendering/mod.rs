mod dirty_spans;
pub use dirty_spans::*;

mod commands;
pub use commands::*;

mod encoder;
pub use encoder::*;

mod presenter;
pub use presenter::*;

pub mod pen;
mod scroll_detection;
pub use pen::*;

pub use scroll_detection::*;

mod drawing_context;
pub use drawing_context::*;


#[cfg(test)]
mod simulator;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Buffer, Cell, Grapheme};
    use ansi::{Attribute, Style, Color, SelectGraphicRendition, Styled};

    /// "ab cd" → row of single-width cells; '世' as a marker for
    /// wide-head + continuation would need a custom builder — done
    /// explicitly in the wide test below.
    fn row(s: &str) -> Vec<Cell> {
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
        let prev = Buffer::from_grid(vec![row("abcde")]);
        let next = Buffer::from_grid(vec![row("aXcYe")]);
        let spans: Vec<_> = DirtySpans::new(&prev, &next).collect();
        assert_eq!(spans, vec![Span::new(1..2, 0), Span::new(3..4, 0),]);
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
        let next = Buffer::from_grid(vec![row("abXd")]);
        let spans: Vec<_> = DirtySpans::new(&prev, &next).collect();
        assert_eq!(spans, vec![Span::new(1..3, 0)]);
    }

    #[test]
    fn coalesce_merges_small_gaps_only() {
        let spans = vec![
            Span::new(0..2, 0),
            Span::new(4..6, 0),  // gap 2
            Span::new(9..10, 0), // gap 3
            Span::new(0..1, 1),  // different row
        ];
        let out: Vec<_> = Coalesce::new(spans.clone().into_iter())
            .with_max_gap(2)
            .collect();
        assert_eq!(
            out,
            vec![Span::new(0..6, 0), Span::new(9..10, 0), Span::new(0..1, 1),]
        );
    }

    // ── stage 3 golden ──────────────────────────────────────────────────

    #[test]
    fn commands_golden() {
        // prev: "ab cd " → next: "aX c世" (世 wide at cols 4-5), X bold
        let prev = Buffer::from_grid(vec![row("ab cd ")]);
        let next = Buffer::from_grid(vec![vec![
            Cell::new("a"),
            Cell::new("X").with(Attribute::Bold),
            Cell::new(" "),
            Cell::new("c"),
            Cell::new("世"),
            Cell::CONTINUATION,
        ]]);

        let cmds: Vec<_> = Commands::from_coalesced_spans(&prev, &next)
            .with_max_gap(1)
            .collect();

        assert_eq!(
            cmds,
            vec![
                Command::Move { y: 0, x: 1 },
                Command::Style(Style::Bold),
                Command::Grapheme {
                    grapheme: Grapheme::new("X"),
                    width: 1
                },
                Command::Move { y: 0, x: 4 },
                Command::Style(Style::default()),
                Command::Grapheme {
                    grapheme: Grapheme::new("世"),
                    width: 2
                },
            ]
        );
    }

    #[test]
    fn commands_emit_erase_for_blank_tails() {
        // The span's tail and everything beyond it to end-of-row is one
        // uniform blank → handed over whole as Erase.
        let prev = Buffer::from_grid(vec![row("abcde")]);
        let next = Buffer::from_grid(vec![row("aX   ")]);

        let cmds: Vec<_> = Commands::from_coalesced_spans(&prev, &next).collect();
        assert_eq!(
            cmds,
            vec![
                Command::Move { y: 0, x: 1 },
                Command::Style(Style::default()),
                Command::Grapheme {
                    grapheme: Grapheme::new("X"),
                    width: 1
                },
                Command::EraseCharacter { n: 3, to_eol: true },
            ]
        );
    }

    #[test]
    fn commands_run_length_identical_cells() {
        // "aaaaa" is one Repeat; the interior blank pair (text follows on
        // the row, so not to-eol) is an Erase.
        let prev = Buffer::from_grid(vec![row("12345678")]);
        let next = Buffer::from_grid(vec![row("aaaaa  8")]);

        let cmds: Vec<_> = Commands::from_coalesced_spans(&prev, &next).collect();
        assert_eq!(
            cmds,
            vec![
                Command::Move { y: 0, x: 0 },
                Command::Style(Style::default()),
                Command::Repeat {
                    grapheme: Grapheme::new("a"),
                    width: 1,
                    n: 5
                },
                Command::EraseCharacter {
                    n: 2,
                    to_eol: false
                },
            ]
        );
    }

    #[test]
    fn erase_needs_the_whole_row_tail_blank() {
        // EL erases to end-of-line — a clean text cell beyond the span
        // downgrades the blank run to a span-tail erase (ECH territory).
        let prev = Buffer::from_grid(vec![row("abcde")]);
        let next = Buffer::from_grid(vec![row("a   e")]);

        let cmds: Vec<_> = Commands::from_coalesced_spans(&prev, &next).collect();
        assert_eq!(
            cmds,
            vec![
                Command::Move { y: 0, x: 1 },
                Command::Style(Style::default()),
                Command::EraseCharacter {
                    n: 3,
                    to_eol: false
                },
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
        let to = Style {
            attributes: Attribute::Faint,
            ..Style::default()
        };
        assert_eq!(apply(from, [SelectGraphicRendition::Diff(from, to)]), to);
    }

    // ── scroll ──────────────────────────────────────────────────────────

    #[test]
    fn scroll_detect_and_apply_roundtrip() {
        // 8 distinct rows; next = prev scrolled up by 2, two fresh rows
        // at the bottom.
        let mk = |i: usize| row(&format!("row{i}--"));
        let prev = Buffer::from_grid((0..8).map(mk));
        let mut next_rows: Vec<Vec<Cell>> = (2..8).map(mk).collect();
        next_rows.push(row("fresh1"));
        next_rows.push(row("fresh2"));
        let next = Buffer::from_grid(next_rows);

        let scroll = ScrollDetection(&prev, &next)
            .detect()
            .expect("scroll detected");
        assert_eq!(scroll.by, 2);
        assert_eq!((scroll.top, scroll.bottom), (0, 7));

        let mut model = prev.clone();
        scroll.apply(&mut model);

        // residue must be confined to the exposed rows
        let dirty_rows: std::collections::HashSet<u16> =
            DirtySpans::new(&model, &next).map(|s| s.y).collect();
        assert!(dirty_rows.iter().all(|&r| r >= 6), "{dirty_rows:?}");
    }

    #[test]
    fn blank_rows_do_not_hallucinate_scrolls() {
        let blank = || row("       ");
        let prev = Buffer::from_grid([row("headerA"), blank(), blank(), blank(), blank(), blank()]);
        let next = Buffer::from_grid(vec![
            row("headerB"),
            blank(),
            blank(),
            blank(),
            blank(),
            blank(),
        ]);
        assert_eq!(ScrollDetection(&prev, &next).detect(), None);
    }

    // The end-to-end SimTerm oracle — the one test that catches encoder
    // state *drift*, which no pure-stage test can see — lives in `sim.rs`.
}
