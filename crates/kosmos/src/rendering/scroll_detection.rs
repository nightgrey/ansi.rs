// ═══════════════════════════════════════════════════════════════════════
// Scroll detection — hash, vote, verify
// ═══════════════════════════════════════════════════════════════════════

use crate::{Buffer, Cell};
use ansi::{Styled};
use std::collections::HashMap;
use std::hash::Hasher;
use std::iter;
use std::ops::Range;

/// One `ScrollComamnd` per frame, biggest win only — the diff eats the rest.
/// (Full hashmap.c handles multiple simultaneous regions; consciously
/// out of scope. The seam for later: return `SmallVec`<ScrollComamnd>, apply
/// each in sequence.)
pub struct ScrollDetection<'a>(pub &'a Buffer, pub &'a Buffer);

impl ScrollDetection<'_> {
    const MIN_VOTES: u32 = 3;

    #[must_use]
    pub fn detect(&self) -> Option<Scroll> {
        let prev = self.0;
        let next = self.1;

        // Cheap gate before any hashing: fewer than MIN_VOTES rows changed
        // in place can't be a scroll worth taking — a beneficial scroll
        // (run ≥ 3, run > 2|k|) changes at least that many rows, and in the
        // k-periodic corner case where it wouldn't, repainting the few
        // changed rows through the ordinary diff is cheaper than the scroll
        // anyway. Row equality is a memcmp-speed scan, so quiet frames now
        // skip detection entirely instead of hashing every cell of both
        // buffers (which dominated the no-change present at ~77%).
        let mut changed = 0;
        for y in 0..next.height {
            if prev.get_row(y) != next.get_row(y) {
                changed += 1;
                if changed >= ScrollDetection::MIN_VOTES {
                    break;
                }
            }
        }
        if changed < ScrollDetection::MIN_VOTES {
            return None;
        }

        let (ph, nh) = (
            ScrollDetection::hash_buffer(prev),
            ScrollDetection::hash_buffer(next),
        );
        let blank = ScrollDetection::empty_hash(prev.width);

        let votes = ScrollDetection::vote_shifts(&ph, &nh, blank);
        let (&k, &n) = votes.iter().max_by_key(|(_, n)| *n)?;
        if n < ScrollDetection::MIN_VOTES {
            return None;
        }

        // Verify: hashes lie (rarely, but a false scroll paints garbage —
        // never trust, always verify). Longest contiguous run of real cell
        // equality next[y] == prev[y + k].
        let h = next.height;
        let run = ScrollDetection::longest_true_run(0..h, |y| {
            let py = y as i16 + k;
            (0..h as i16).contains(&py)
                && nh[y as usize] == ph[py as usize] // cheap gate
                && next.get_row(y) == prev.get_row(py as u16) // truth
        })?;

        // Cost guard: a scroll costs ~DECSTBM + SU/SD + reset (~20 bytes)
        // and forces repainting |k| exposed lines. Only worth it if the
        // matched run is substantial.
        let len = (run.end - run.start) as i16;
        if len <= 2 * k.abs() || len < 3 {
            return None;
        }

        // Region must cover both where content *was* and where it *lands*.
        // k > 0 (SU): run rows y took content from prev[y+k]; exposed rows
        //   sit below the run → bot = run.end - 1 + k.
        // k < 0 (SD): content came from above; exposed rows sit at the top
        //   → top = run.start + k (k negative), bot = run.end - 1.
        let (top, bot) = if k > 0 {
            (run.start, run.end - 1 + k as u16)
        } else {
            ((run.start as i16 + k) as u16, run.end - 1)
        };
        debug_assert!(bot < h);

        Some(Scroll {
            top,
            bottom: bot,
            by: k,
        })
    }

    /// A [`Color`](ansi::Color) packed into 32 bits for hashing. `Red` and
    /// `Index(1)` intentionally collide — hash matches are only ever *votes*;
    /// the verify step compares real cells before anything is emitted.
    #[inline]
    fn color_bits(color: ansi::Color) -> u32 {
        match color {
            ansi::Color::Rgb(r, g, b) => {
                0x0100_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
            }
            other => match other.index() {
                Some(i) => 0x0200_0000 | u32::from(i),
                None => 0x0300_0000,
            },
        }
    }

    /// Row hash with two fixed-width hasher writes per cell. The derived
    /// per-field `Hash` fed the hasher a stream of tiny writes (enum
    /// discriminants, single bytes) and was the presenter's hottest path.
    fn hash<'a>(cells: impl IntoIterator<Item = &'a Cell>) -> u64 {
        let mut hasher = rapidhash::fast::RapidHasher::default();
        for c in cells {
            let style = c.style();
            let glyph = u64::from(u32::from_ne_bytes(*c.grapheme().as_inner()))
                | (c.display_width() as u64) << 32
                | u64::from(style.attributes.into_inner()) << 40;
            let colors = u64::from(ScrollDetection::color_bits(style.foreground))
                | u64::from(ScrollDetection::color_bits(style.background)) << 32;
            hasher.write_u64(glyph);
            hasher.write_u64(colors);
        }
        hasher.finish()
    }

    fn hash_buffer(buf: &Buffer) -> Vec<u64> {
        (0..buf.height)
            .map(|y| ScrollDetection::hash(buf.get_row(y)))
            .collect()
    }

    fn empty_hash(width: u16) -> u64 {
        ScrollDetection::hash(iter::repeat_n(&Cell::EMPTY, width as usize))
    }

    /// Every hash match at row-distance `k` is a vote for shift `k`.
    ///
    /// The `blank` filter is correctness of *judgment*, not an optimization:
    /// blank rows match every other blank row, and TUI screens are full of
    /// them — without the filter they'd vote for every shift at once and
    /// we'd hallucinate scrolls constantly. (ncurses hashmap.c's hard-won
    /// lesson.)
    fn vote_shifts(ph: &[u64], nh: &[u64], blank: u64) -> HashMap<i16, u32> {
        let mut index: HashMap<u64, Vec<u16>> = HashMap::new();
        for (y, &h) in ph.iter().enumerate() {
            if h != blank {
                index.entry(h).or_default().push(y as u16);
            }
        }
        let mut votes: HashMap<i16, u32> = HashMap::new();
        for (ny, &h) in nh.iter().enumerate() {
            if h == blank {
                continue;
            }
            for &py in index.get(&h).into_iter().flatten() {
                *votes.entry(py as i16 - ny as i16).or_insert(0) += 1;
            }
        }
        votes.remove(&0); // no-shift isn't a scroll
        votes
    }

    fn longest_true_run(range: Range<u16>, pred: impl Fn(u16) -> bool) -> Option<Range<u16>> {
        let mut best: Option<Range<u16>> = None;
        let mut start: Option<u16> = None;
        for y in range.clone() {
            match (pred(y), start) {
                (true, None) => start = Some(y),
                (false, Some(s)) => {
                    if best.as_ref().is_none_or(|b| y - s > b.end - b.start) {
                        best = Some(s..y);
                    }
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            let y = range.end;
            if best.as_ref().is_none_or(|b| y - s > b.end - b.start) {
                best = Some(s..y);
            }
        }
        best
    }
}

/// A detected scroll as a plain fact — rows `top..=bottom` moved by `by`
/// (positive = up, toward the top). It becomes two things downstream: a
/// wire command ([`Command::Scroll`](crate::Command::Scroll)) and a model
/// operation on the caller's screen buffer ([`apply`](Scroll::apply)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scroll {
    pub top: u16,
    pub bottom: u16,
    pub by: i16,
}
impl Scroll {
    /// Applies this scroll to `buffer` the way the terminal applies SU/SD
    /// within a DECSTBM region: rows rotate out of the region's moving
    /// edge and the exposed rows are blank. See [`Buffer::scroll_region`].
    pub fn apply(self, buffer: &mut Buffer) {
        buffer.scroll_region(self.top, self.bottom, self.by);
    }
}
