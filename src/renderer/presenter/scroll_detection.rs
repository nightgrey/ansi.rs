use std::{cmp::Reverse, collections::HashMap, hash::Hasher, iter, ops::Range};

use crate::renderer::encoder::pen::Span;
use crate::{Buffer, Cell};
use ansi::{Capabilities, Styled};
use smallvec::SmallVec;

/// A scroll region and its shift, ready for `DECSTBM` + `SU`/`SD`.
///
/// `by > 0` is scroll-up: `next[y] == prev[y + by]`, exposed rows land at the
/// bottom of `[top, bottom]`. `by < 0` is scroll-down, exposed rows at the top.
/// The region always covers both where content *was* and where it *lands*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scroll {
    /// First row of the region, inclusive.
    pub top: u16,
    /// Last row of the region, inclusive.
    pub bottom: u16,
    /// Rows of shift: positive is up (`SU`), negative is down (`SD`).
    pub by: i16,
}

impl Scroll {
    pub fn is_supported(&self, capabilities: Capabilities) -> bool {
        if self.by > 0 {
            capabilities.contains(Capabilities::SU)
        } else {
            capabilities.contains(Capabilities::SD)
        }
    }
    /// `true` when either region would move rows the other covers.
    #[inline]
    fn intersects(&self, other: Self) -> bool {
        self.top <= other.bottom && other.top <= self.bottom
    }

    /// The number of rows the region spans.
    #[inline]
    fn height(&self) -> u16 {
        self.bottom - self.top
    }
}

const MAX_HUNKS: usize = 4;

/// Iterator returned by [`ScrollDetection::run`]. Ordered top to bottom;
/// regions are pairwise disjoint, so they can be applied in any order.
pub type Scrolls<'a> = smallvec::Drain<'a, Scroll, MAX_HUNKS>;

/// Where a given row hash lives in the previous frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Where {
    /// Exactly one previous row carries it — the row, as an anchor.
    One(u16),
    /// More than one — ambiguous, never an anchor.
    Many,
}

/// Frame-to-frame scroll detection.
///
/// Holds the previous frame's row hashes so a frame only hashes the rows the
/// caller reports as changed. The invariant is that the `prev` handed to
/// [`detect`](Self::run) is the previous call's `next`, and that `dirty`
/// covers every row where they differ — but breaking either is
/// safety-neutral, not a correctness bug: every candidate is confirmed against
/// real cells before it is emitted, so a stale cache can only cost a scroll,
/// never paint garbage.
#[derive(Default, Debug)]
pub struct ScrollDetection {
    /// Committed hashes: after a call, these describe `next`.
    hashes: Vec<u64>,
    /// Scratch; after the swap in `run`, holds `prev`'s hashes.
    scratch: Vec<u64>,
    /// `next` row -> the `prev` row it came from.
    map: Vec<Option<u16>>,
    /// `prev` row hash -> where it lives.
    index: HashMap<u64, Where>,
    /// `next` row hash -> how often it appears.
    counts: HashMap<u64, u8>,
    /// The scrolls accepted this frame, largest region first until dedup.
    hunks: SmallVec<Scroll, MAX_HUNKS>,
}

impl ScrollDetection {
    /// Floor on run length. Below this the ordinary diff wins outright.
    const MIN_RUN: u16 = 3;

    /// A scroll saves repainting `run * width` cells and costs ~20 bytes of
    /// escape plus the repaint of the rows it exposes. Judging in cells rather
    /// than rows is what makes the threshold mean the same thing on a 40-column
    /// pane and a 200-column one.
    const THRESHOLD: u32 = 100;

    /// Bound on the exhaustive fallback only — the anchor path finds a shift of
    /// any distance. Past this, duplicate-heavy content scrolled a long way
    /// falls back to the plain diff.
    const MAX_FALLBACK_SHIFT: i16 = 64;

    /// A detector with an empty row-hash cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `dirty` is the caller's differs-from-presented row spans (half-open).
    /// Overlapping spans are permitted; they only cost a redundant rehash.
    #[must_use]
    pub fn run(
        &mut self,
        prev: &Buffer,
        next: &Buffer,
        spans: impl Iterator<Item = Span>,
    ) -> Scrolls<'_> {
        self.hunks.clear();
        self.run_impl(prev, next, spans);
        self.hunks.drain(..)
    }

    /// Drop the cache — call after anything mutates the shadow buffer behind
    /// this detector's back. Costs one full rehash on the next frame.
    pub fn invalidate(&mut self) {
        self.hashes.clear();
    }

    /// Exhaustive shift scan over hashes, smallest magnitude first so ties
    /// prefer the shift that exposes fewer rows. Finds one region: it only runs
    /// when the anchor pass found nothing, and the content that gets it here is
    /// rarely structured enough for several.
    fn scan_shifts(
        prev: &Buffer,
        next: &Buffer,
        prev_h: &[u64],
        next_h: &[u64],
        blank: u64,
        width: u16,
    ) -> Option<Scroll> {
        let h = next_h.len() as i16;
        let max = Self::MAX_FALLBACK_SHIFT.min(h - 1);
        let mut best: Option<(Range<u16>, i16)> = None;

        for mag in 1..=max {
            for k in [mag, -mag] {
                // Rows whose source `y + k` is on screen.
                let (lo, hi) = if k > 0 { (0, h - k) } else { (-k, h) };
                let reach = (hi - lo) as u16;
                if best.as_ref().is_some_and(|(r, _)| reach <= r.end - r.start) {
                    continue; // can't beat what we have
                }

                let run = Self::longest_true_run(lo as u16..hi as u16, |y| {
                    let py = (y as i16 + k) as usize;
                    next_h[y as usize] != blank && next_h[y as usize] == prev_h[py]
                });
                if let Some(run) = run {
                    if best
                        .as_ref()
                        .is_none_or(|(b, _)| run.end - run.start > b.end - b.start)
                    {
                        best = Some((run, k));
                    }
                }
            }
        }

        let (run, k) = best?;
        Self::confirm(prev, next, run, k, width)
    }

    /// Hashes lie — rarely, but a false scroll paints garbage. Trim the
    /// candidate to its longest sub-run of real cell equality, then check the
    /// trimmed run still pays.
    fn confirm(
        prev: &Buffer,
        next: &Buffer,
        span: Range<u16>,
        k: i16,
        width: u16,
    ) -> Option<Scroll> {
        let h = next.height() as i16;
        let run = Self::longest_true_run(span, |y| {
            let py = y as i16 + k;
            (0..h).contains(&py) && next.row(y) == prev.row(py as u16)
        })?;

        let len = run.end - run.start;
        if !Self::pays(len, k, width) {
            return None;
        }

        // k > 0 (SU): rows took content from prev[y + k]; exposed rows sit
        //   below the run -> bottom = run.end - 1 + k.
        // k < 0 (SD): content came from above; exposed rows sit at the top
        //   -> top = run.start + k.
        // Both stay in bounds: the predicate above required y + k in 0..h.
        let (top, bottom) = if k > 0 {
            (run.start, run.end - 1 + k as u16)
        } else {
            ((run.start as i16 + k) as u16, run.end - 1)
        };
        debug_assert!(bottom < next.height() && top <= bottom);

        Some(Scroll { top, bottom, by: k })
    }

    /// Saves `len * width` cells, costs the escape plus a repaint of the `|k|`
    /// rows the scroll exposes inside the region.
    #[inline]
    fn pays(len: u16, k: i16, width: u16) -> bool {
        len >= Self::MIN_RUN
            && len as i16 > k.abs()
            && u32::from(len) * u32::from(width) >= Self::THRESHOLD
    }

    fn longest_true_run(range: Range<u16>, pred: impl Fn(u16) -> bool) -> Option<Range<u16>> {
        let mut best: Option<Range<u16>> = None;
        let mut start: Option<u16> = None;
        let close = |best: &mut Option<Range<u16>>, s: u16, y: u16| {
            if best.as_ref().is_none_or(|b| y - s > b.end - b.start) {
                *best = Some(s..y);
            }
        };
        for y in range.clone() {
            match (pred(y), start) {
                (true, None) => start = Some(y),
                (false, Some(s)) => {
                    close(&mut best, s, y);
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            close(&mut best, s, range.end);
        }
        best
    }

    /// A [`Color`](ansi::Color) packed into 32 bits. `Red` and `Index(1)`
    /// intentionally collide — hash matches are only ever candidates; the
    /// confirm step compares real cells before anything is emitted.
    #[inline]
    fn color(color: ansi::Color) -> u32 {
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

    /// Row hash with two fixed-width hasher writes per cell, over *semantic*
    /// fields rather than raw cell storage. Anything buffer-local (an interned
    /// index, a generation counter) must be resolved to its payload before it
    /// goes in here, or byte-identical rows will hash apart.
    fn hash<'a>(cells: impl IntoIterator<Item = &'a Cell>) -> u64 {
        let mut hasher = rapidhash::fast::RapidHasher::default();
        for c in cells {
            let style = c.style();
            let glyph = u64::from(c.grapheme.to_bits())
                | (c.width() as u64) << 32
                | u64::from(style.attributes.into_inner()) << 40;
            let colors = u64::from(Self::color(style.foreground))
                | u64::from(Self::color(style.background)) << 32;
            hasher.write_u64(glyph);
            hasher.write_u64(colors);
        }
        hasher.finish()
    }

    fn rehash(into: &mut Vec<u64>, buf: &Buffer) {
        into.clear();
        into.extend((0..buf.height()).map(|y| Self::hash(buf.row(y))));
    }

    fn run_impl(&mut self, prev: &Buffer, next: &Buffer, spans: impl IntoIterator<Item = Span>) {
        let (w, h) = (next.width(), next.height());

        // Geometry change: nothing meaningful to scroll, and the cache
        // describes a buffer that no longer exists.
        if prev.width() != w || prev.height() != h {
            Self::rehash(&mut self.hashes, next);
            return;
        }
        if self.hashes.len() != h as usize {
            Self::rehash(&mut self.hashes, prev); // cold start
        }

        // Rows outside `dirty` are equal by definition, so their cached hash is
        // valid by construction. A frame hashes only the cells that moved.
        self.scratch.clear();
        self.scratch.extend_from_slice(&self.hashes);
        let mut changed = 0u32;
        for span in spans {
            changed += 1;
            self.scratch[(span.y) as usize] = Self::hash(next.row(span.y));
        }
        // Commit before any early return: `hashes` = next, `scratch` = prev.
        std::mem::swap(&mut self.hashes, &mut self.scratch);

        // A beneficial scroll moves at least MIN_RUN rows, so it dirties at
        // least that many. Quiet frames stop here having done no work at all.
        if changed < u32::from(Self::MIN_RUN) {
            return;
        }

        let (prev_h, next_h) = (&self.scratch[..], &self.hashes[..]);
        let blank = Self::hash(iter::repeat_n(&Cell::EMPTY, w as usize));
        let (map, index, counts) = (&mut self.map, &mut self.index, &mut self.counts);

        // Anchors: hashes appearing exactly once on each side. Uniqueness is
        // what keeps this honest — a repeated row is no evidence of a shift.
        // Blank rows are filtered on top of that because a screen full of them
        // would otherwise match at every shift at once (hashmap.c's lesson,
        // and the one thing zr_scroll_scan_delta_dir has no defence against).
        index.clear();
        for (py, &hh) in prev_h.iter().enumerate() {
            if hh != blank {
                index
                    .entry(hh)
                    .and_modify(|w| *w = Where::Many)
                    .or_insert(Where::One(py as u16));
            }
        }
        counts.clear();
        for &hh in next_h {
            if hh != blank {
                let c = counts.entry(hh).or_insert(0);
                *c = c.saturating_add(1);
            }
        }

        map.clear();
        map.resize(h as usize, None);
        let mut anchors = 0u32;
        for (ny, &hh) in next_h.iter().enumerate() {
            if hh == blank || counts.get(&hh) != Some(&1) {
                continue;
            }
            if let Some(&Where::One(py)) = index.get(&hh) {
                // A shift-0 anchor is a row that simply didn't move. It carries
                // no scroll information and, left in, will claim map slots
                // inside a real shifted run and split it below MIN_RUN.
                if py as usize != ny {
                    map[ny] = Some(py);
                    anchors += 1;
                }
            }
        }

        // Grow each anchor both ways while the hashes keep agreeing. Ambiguous
        // rows that could never anchor themselves get pulled in by their
        // neighbours, which is what turns anchors into hunks.
        let last = h as usize;
        for ny in 0..last {
            let Some(py) = map[ny] else { continue };
            let py = py as usize;

            let mut d = 1;
            while ny + d < last
                && py + d < last
                && map[ny + d].is_none()
                && next_h[ny + d] == prev_h[py + d]
                && next_h[ny + d] != blank
            {
                map[ny + d] = Some((py + d) as u16);
                d += 1;
            }

            let mut d = 1;
            while ny >= d
                && py >= d
                && map[ny - d].is_none()
                && next_h[ny - d] == prev_h[py - d]
                && next_h[ny - d] != blank
            {
                map[ny - d] = Some((py - d) as u16);
                d += 1;
            }
        }

        // Maximal contiguous runs of equal nonzero shift.
        let mut cands: SmallVec<Scroll, MAX_HUNKS> = SmallVec::new();
        let mut y = 0usize;
        while y < last {
            let Some(py) = map[y] else {
                y += 1;
                continue;
            };
            let k = py as i16 - y as i16;
            let mut end = y + 1;
            while end < last && map[end].is_some_and(|p| p as i16 - end as i16 == k) {
                end += 1;
            }
            if k != 0 {
                if let Some(s) = Self::confirm(prev, next, y as u16..end as u16, k, w) {
                    cands.push(s);
                }
            }
            y = end;
        }

        // Zero anchors means no row was unique in both buffers — a log of
        // repeated lines, a table of identical rules, a mostly-empty screen.
        // That is precisely the content the anchor pass cannot see and an
        // exhaustive shift scan can. Gating on `anchors == 0` rather than "no
        // hunks accepted" keeps the scan off the common busy frame: if anchors
        // existed and didn't pay, brute force won't rescue them either.
        if anchors == 0 {
            if let Some(s) = Self::scan_shifts(prev, next, prev_h, next_h, blank, w) {
                cands.push(s);
            }
        }

        // Two regions that overlap cannot both be applied: the second would
        // copy rows the first already moved, and it was verified against the
        // *original* prev. Keep the biggest wins, drop the rest to the diff.
        cands.sort_unstable_by_key(|s| Reverse(s.height()));
        for c in cands {
            if !self.hunks.iter().any(|a| a.intersects(c)) {
                self.hunks.push(c);
            }
        }
        self.hunks.sort_unstable_by_key(|s| s.top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Buffer;
    use crate::renderer::presenter::spans::Spans;

    /// One row per string, left-aligned, rest of the row blank.
    fn screen(width: u16, rows: &[&str]) -> Buffer {
        let mut buffer = Buffer::new(width, rows.len() as u16);
        for (y, text) in rows.iter().enumerate() {
            for (x, ch) in text.chars().enumerate() {
                buffer[(x as u16, y as u16)] = Cell::new(ch);
            }
        }
        buffer
    }

    fn detect(front: &Buffer, back: &Buffer) -> Vec<Scroll> {
        ScrollDetection::new()
            .run(front, back, Spans::new(front, back).coalescing())
            .collect::<Vec<_>>()
    }

    #[test]
    fn the_anchor_path_finds_an_ordinary_scroll() {
        let front = screen(
            80,
            &[
                "one", "two", "three", "four", "five", "six", "seven", "eight",
            ],
        );
        let back = screen(
            80,
            &[
                "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            ],
        );
        // Rows 0..6 took their content from front[y + 2]; rows 6..8 are new.
        // The region runs to the bottom because the scroll must cover both the
        // matched run and the rows it exposes.
        assert_eq!(
            detect(&front, &back),
            [Scroll {
                top: 0,
                bottom: 7,
                by: 2
            }]
        );
    }

    #[test]
    fn the_fallback_finds_a_shift_when_no_row_can_anchor() {
        // Every row of `front` appears exactly twice, so no hash is unique on
        // both sides and the anchor pass produces nothing at all — this is the
        // content the ncurses matcher is structurally blind to, and the only
        // reason the exhaustive scan exists.
        let cycle = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"];
        let front = screen(80, &[cycle, cycle].concat());
        let back = screen(
            80,
            &[
                // front shifted up by three...
                "delta",
                "echo",
                "foxtrot",
                "alpha",
                "bravo",
                "charlie",
                "delta",
                "echo",
                "foxtrot",
                // ...and three rows of genuinely new content exposed below.
                "new one",
                "new two",
                "new three",
            ],
        );

        // Three shifts match here: +3 (run of 9), -3 (run of 6, the period
        // reading it backwards) and +9 (run of 3, matching the second copy of
        // the cycle). Longest verified run wins, and +9 would be rejected by
        // the cost guard anyway — it exposes more rows than it moves.
        assert_eq!(
            detect(&front, &back),
            [Scroll {
                top: 0,
                bottom: 11,
                by: 3
            }]
        );
    }

    #[test]
    fn a_scroll_too_small_to_pay_for_itself_is_left_to_the_diff() {
        // Same shape as the ordinary case, but three moved rows on a narrow
        // pane save only 60 cells — under the THRESHOLD (100), so the plain
        // diff is cheaper than DECSTBM plus repainting the exposed rows.
        let front = screen(20, &["one", "two", "three", "four", "five"]);
        let back = screen(20, &["three", "four", "five", "six", "seven"]);

        assert_eq!(detect(&front, &back), []);
    }

    #[test]
    fn rows_outside_the_dirty_spans_are_assumed_unchanged() {
        // The cache trusts `dirty` to be complete. Understating it costs a
        // scroll and never correctness — worth pinning, because the failure is
        // silent and this is the invariant a caller is most likely to break.
        let front = screen(
            80,
            &[
                "one", "two", "three", "four", "five", "six", "seven", "eight",
            ],
        );
        let back = screen(
            80,
            &[
                "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            ],
        );

        assert_eq!(
            ScrollDetection::new()
                .run(&front, &back, iter::empty::<Span>())
                .collect::<Vec<_>>(),
            []
        );
    }
}
