//! The SimTerm oracle: a simulated terminal that interprets exactly the
//! sequences the presenter pipeline can emit, fed multi-frame random buffers
//! and checked cell-for-cell after every `present()`.
//!
//! This is the one test that catches encoder state *drift* — the tracked pen
//! disagreeing with where a real terminal's cursor would be — which no
//! pure-stage test can see. The model is deliberately strict where the
//! encoder makes promises instead of clamping: out-of-bounds targets and
//! relative moves in the delayed-wrap (phantom) state panic instead of
//! emulating terminal-specific forgiveness, so drift is caught at the move
//! that exposes it rather than as a mysterious grid mismatch later.
//!
//! Known model choices (kept in sync with the encoder's contract):
//! - BCE: scrolls (SU/SD) and erases (EL/ECH) fill with a blank carrying
//!   the *current* background — the encoder's reset-bg-before-scroll
//!   invariant is verified by construction, since our `next` buffers
//!   assume default.
//! - REP repeats the last *printed* grapheme, strictly: any control or
//!   escape other than REP itself invalidates it, because that's the only
//!   shape the encoder emits (print, then repeat, atomically).
//! - SGR "23" is parsed as reset-Italic (standard ANSI). The crate also uses
//!   "23" to *set* UnderlineCurly, so the random alphabet below excludes
//!   UnderlineCurly (and its cousins with ambiguous codes).

use crate::presenter::{EncoderOptions, Presenter};
use crate::{Buffer, Cell, Graphemes};
use ansi::styled::Styled;
use ansi::{Attribute, Capabilities, Color, Style};
use std::cell::RefCell;
use std::io;
use std::io::Write;
use std::rc::Rc;
use unicode_segmentation::UnicodeSegmentation;

struct SimTerm {
    grid: Vec<Vec<Cell>>,
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    style: Style,
    /// DECSTBM top/bottom margins, inclusive, 0-indexed. `None` = full screen.
    margins: Option<(usize, usize)>,
    /// Printed through the last column: the cursor is in the delayed-wrap
    /// state real terminals disagree about — only absolute moves may follow.
    phantom: bool,
    /// The last *graphic character* printed, for REP. Strict model: any
    /// control or escape invalidates it — ECMA-48 only defines REP right
    /// after the character it repeats, and the encoder emits it that way.
    last_print: Option<String>,
}

impl SimTerm {
    fn new(width: u16, height: u16) -> Self {
        Self {
            grid: vec![vec![Cell::EMPTY; width as usize]; height as usize],
            width: width as usize,
            height: height as usize,
            x: 0,
            y: 0,
            style: Style::None,
            margins: None,
            phantom: false,
            last_print: None,
        }
    }

    fn buffer(&self) -> Buffer {
        Buffer::from_grid(self.grid.clone())
    }

    fn feed(&mut self, bytes: &[u8]) {
        let mut i = 0;
        while i < bytes.len() {
            i += match bytes[i] {
                0x1B => self.escape(&bytes[i..]),
                b'\r' => {
                    self.last_print = None;
                    self.x = 0;
                    self.phantom = false;
                    1
                }
                b'\n' => {
                    self.last_print = None;
                    self.line_feed();
                    1
                }
                0x08 => {
                    self.last_print = None;
                    self.relative("BS");
                    assert!(self.x > 0, "BS at column 0");
                    self.x -= 1;
                    1
                }
                _ => self.text(&bytes[i..]),
            };
        }
    }

    /// A relative move is only meaningful when the sender knows where the
    /// cursor is — which in the phantom state it cannot.
    fn relative(&self, op: &str) {
        assert!(
            !self.phantom,
            "{op} in the delayed-wrap state — the encoder moved relative to a forgotten cursor"
        );
    }

    fn text(&mut self, bytes: &[u8]) -> usize {
        let len = bytes
            .iter()
            .position(|&b| b < 0x20 || b == 0x7F)
            .unwrap_or(bytes.len());
        let text = std::str::from_utf8(&bytes[..len]).expect("text run must be valid UTF-8");
        for grapheme in text.graphemes(true) {
            self.print(grapheme);
        }
        len
    }

    fn print(&mut self, grapheme: &str) {
        assert!(
            !self.phantom,
            "print in the delayed-wrap state — the encoder must CUP after a full-width row"
        );
        let cell = Cell::new(grapheme).replaced(self.style);
        let w = cell.display_width();
        assert!(w >= 1, "printing a zero-width cluster");
        assert!(
            self.x + w <= self.width,
            "print past the right edge at ({}, {})",
            self.x,
            self.y
        );

        // Overwriting half of a wide pair blanks the orphaned other half
        // (keeping its style), like real terminals do.
        if self.grid[self.y][self.x].is_continuation() {
            let head = &mut self.grid[self.y][self.x - 1];
            *head = Cell::EMPTY.replaced(head.style());
        }
        let last = self.x + w - 1;
        if self.grid[self.y][last].display_width() == 2 && last + 1 < self.width {
            let head_style = self.grid[self.y][last].style();
            let cont = &mut self.grid[self.y][last + 1];
            if cont.is_continuation() {
                *cont = Cell::EMPTY.replaced(head_style);
            }
        }

        self.grid[self.y][self.x] = cell;
        for k in 1..w {
            self.grid[self.y][self.x + k] = Cell::CONTINUATION;
        }
        self.x += w;
        if self.x >= self.width {
            self.phantom = true;
        }
        self.last_print = Some(grapheme.to_owned());
    }

    fn line_feed(&mut self) {
        self.relative("LF");
        let bottom = self.margins.map_or(self.height - 1, |(_, b)| b);
        if self.y == bottom {
            self.scroll_up(1);
        } else {
            self.y += 1;
            assert!(self.y < self.height, "LF ran off the screen");
        }
    }

    fn reverse_index(&mut self) {
        self.relative("RI");
        let top = self.margins.map_or(0, |(t, _)| t);
        if self.y == top {
            self.scroll_down(1);
        } else {
            self.y -= 1;
        }
    }

    /// The BCE blank: erased cells take the *current* background.
    fn blank(&self) -> Cell {
        Cell::EMPTY.replaced(Style {
            background: self.style.background,
            ..Style::None
        })
    }

    fn scroll_up(&mut self, n: usize) {
        let blank = self.blank();
        let (top, bottom) = self.margins.unwrap_or((0, self.height - 1));
        let region = &mut self.grid[top..=bottom];
        let n = n.min(region.len());
        let exposed = region.len() - n;
        region.rotate_left(n);
        for row in &mut region[exposed..] {
            row.fill(blank);
        }
    }

    fn scroll_down(&mut self, n: usize) {
        let blank = self.blank();
        let (top, bottom) = self.margins.unwrap_or((0, self.height - 1));
        let region = &mut self.grid[top..=bottom];
        let n = n.min(region.len());
        region.rotate_right(n);
        for row in &mut region[..n] {
            row.fill(blank);
        }
    }

    /// Consumes one escape sequence starting at `s[0] == ESC`, returns its length.
    fn escape(&mut self, s: &[u8]) -> usize {
        match s.get(1) {
            Some(b'M') => {
                self.last_print = None;
                self.reverse_index();
                2
            }
            Some(b'[') => {
                let mut j = 2;
                let private = s.get(j) == Some(&b'?');
                if private {
                    j += 1;
                }
                let start = j;
                while matches!(s.get(j), Some(b'0'..=b'9' | b';')) {
                    j += 1;
                }
                let params: Vec<Option<u16>> = if start == j {
                    Vec::new()
                } else {
                    s[start..j]
                        .split(|&b| b == b';')
                        .map(|p| {
                            (!p.is_empty())
                                .then(|| std::str::from_utf8(p).unwrap().parse().unwrap())
                        })
                        .collect()
                };
                let fin = *s.get(j).expect("truncated CSI sequence");
                self.csi(private, &params, fin);
                j + 1
            }
            other => panic!("unhandled escape introducer {other:?}"),
        }
    }

    fn csi(&mut self, private: bool, params: &[Option<u16>], fin: u8) {
        if private {
            // DEC private mode set/reset — synchronized output brackets.
            // Invisible to the grid.
            assert!(
                matches!(fin, b'h' | b'l'),
                "unhandled private CSI final {:?}",
                fin as char
            );
            return;
        }

        let p =
            |i: usize, default: u16| params.get(i).copied().flatten().unwrap_or(default) as usize;

        if fin != b'b' {
            // Any sequence other than REP itself breaks the "preceding
            // graphic character" chain (strict model — see `last_print`).
            self.last_print = None;
        }

        match fin {
            b'H' => self.jump(p(1, 1) - 1, p(0, 1) - 1), // CUP: row;col
            b'A' => {
                self.relative("CUU");
                let n = p(0, 1);
                assert!(self.y >= n, "CUU past the top");
                self.y -= n;
            }
            b'B' => {
                self.relative("CUD");
                self.y += p(0, 1);
                assert!(self.y < self.height, "CUD past the bottom");
            }
            b'C' => {
                self.relative("CUF");
                self.x += p(0, 1);
                assert!(self.x < self.width, "CUF past the right edge");
            }
            b'D' => {
                self.relative("CUB");
                let n = p(0, 1);
                assert!(self.x >= n, "CUB past the left edge");
                self.x -= n;
            }
            b'd' => self.jump(self.x, p(0, 1) - 1), // VPA
            b'`' => self.jump(p(0, 1) - 1, self.y), // HPA
            b'r' => {
                // DECSTBM. Also homes the cursor.
                let margins = (!params.is_empty()).then(|| {
                    let (top, bottom) = (p(0, 1) - 1, p(1, 1) - 1);
                    assert!(top < bottom && bottom < self.height, "bad DECSTBM margins");
                    (top, bottom)
                });
                self.margins = margins;
                self.jump(0, 0);
            }
            b'S' => self.scroll_up(p(0, 1)),
            b'T' => self.scroll_down(p(0, 1)),
            b'K' => {
                // EL — erase in line, BCE-filled, cursor stays.
                self.relative("EL");
                let blank = self.blank();
                let row = &mut self.grid[self.y];
                match p(0, 0) {
                    0 => row[self.x..].fill(blank),
                    1 => row[..=self.x].fill(blank),
                    2 => row.fill(blank),
                    n => panic!("unhandled EL parameter {n}"),
                }
            }
            b'X' => {
                // ECH — erase n characters, BCE-filled, cursor stays.
                self.relative("ECH");
                let n = p(0, 1);
                assert!(self.x + n <= self.width, "ECH past the right edge");
                let blank = self.blank();
                self.grid[self.y][self.x..self.x + n].fill(blank);
            }
            b'@' => {
                // ICH — insert n blanks at the cursor, BCE-filled, cursor
                // stays; the rest of the line shifts right off the margin.
                // Strict: a pair split at the cursor or at the push-off
                // boundary is terminal-specific orphan territory.
                self.relative("ICH");
                let n = p(0, 1);
                assert!(self.x + n <= self.width, "ICH past the right edge");
                let blank = self.blank();
                let row = &mut self.grid[self.y];
                assert!(
                    !row[self.x].is_continuation() && !row[self.width - n].is_continuation(),
                    "ICH splits a wide pair"
                );
                row[self.x..].rotate_right(n);
                row[self.x..self.x + n].fill(blank);
            }
            b'P' => {
                // DCH — delete n cells at the cursor, cursor stays; the
                // rest of the line shifts left, BCE blanks fill in from
                // the margin. Strict about pair splits, like ICH.
                self.relative("DCH");
                let n = p(0, 1);
                assert!(self.x + n <= self.width, "DCH past the right edge");
                let blank = self.blank();
                let row = &mut self.grid[self.y];
                assert!(
                    !row[self.x].is_continuation()
                        && (self.x + n == self.width || !row[self.x + n].is_continuation()),
                    "DCH splits a wide pair"
                );
                row[self.x..].rotate_left(n);
                row[self.width - n..].fill(blank);
            }
            b'J' => {
                // ED — erase from the cursor to the end of the screen,
                // BCE-filled, cursor stays.
                self.relative("ED");
                assert_eq!(p(0, 0), 0, "only ED-to-end is emitted");
                let blank = self.blank();
                self.grid[self.y][self.x..].fill(blank);
                for row in &mut self.grid[self.y + 1..] {
                    row.fill(blank);
                }
            }
            b'b' => {
                // REP — repeat the preceding graphic character n times.
                let g = self
                    .last_print
                    .take()
                    .expect("REP with no preceding graphic character");
                for _ in 0..p(0, 1) {
                    self.print(&g);
                }
            }
            b'm' => self.sgr(params),
            other => panic!("unhandled CSI final {:?}", other as char),
        }
    }

    /// Absolute positioning — the only movement allowed out of phantom state.
    fn jump(&mut self, x: usize, y: usize) {
        assert!(
            x < self.width && y < self.height,
            "jump out of bounds ({x}, {y})"
        );
        self.x = x;
        self.y = y;
        self.phantom = false;
    }

    fn sgr(&mut self, params: &[Option<u16>]) {
        const NAMED: [Color; 8] = [
            Color::Black,
            Color::Red,
            Color::Green,
            Color::Yellow,
            Color::Blue,
            Color::Magenta,
            Color::Cyan,
            Color::White,
        ];
        const BRIGHT: [Color; 8] = [
            Color::BrightBlack,
            Color::BrightRed,
            Color::BrightGreen,
            Color::BrightYellow,
            Color::BrightBlue,
            Color::BrightMagenta,
            Color::BrightCyan,
            Color::BrightWhite,
        ];

        let params: Vec<u16> = params
            .iter()
            .map(|p| p.expect("omitted SGR parameter"))
            .collect();

        let mut i = 0;
        while i < params.len() {
            let attrs = &mut self.style.attributes;
            match params[i] {
                0 => self.style = Style::None,
                1 => attrs.insert(Attribute::Bold),
                2 => attrs.insert(Attribute::Faint),
                3 => attrs.insert(Attribute::Italic),
                4 => attrs.insert(Attribute::Underline),
                5 => attrs.insert(Attribute::Blink),
                6 => attrs.insert(Attribute::RapidBlink),
                7 => attrs.insert(Attribute::Inverse),
                8 => attrs.insert(Attribute::Invisible),
                9 => attrs.insert(Attribute::Strikethrough),
                21 => attrs.insert(Attribute::UnderlineDouble),
                51 => attrs.insert(Attribute::Frame),
                52 => attrs.insert(Attribute::Encircle),
                53 => attrs.insert(Attribute::Overline),
                22 => attrs.remove(Attribute::Intensity),
                23 => attrs.remove(Attribute::Italic),
                24 => attrs.remove(
                    Attribute::Underline | Attribute::UnderlineDouble | Attribute::UnderlineCurly,
                ),
                25 => attrs.remove(Attribute::Blink | Attribute::RapidBlink),
                27 => attrs.remove(Attribute::Inverse),
                28 => attrs.remove(Attribute::Invisible),
                29 => attrs.remove(Attribute::Strikethrough),
                54 => attrs.remove(Attribute::Frame | Attribute::Encircle),
                55 => attrs.remove(Attribute::Overline),
                n @ 30..=37 => self.style.foreground = NAMED[n as usize - 30],
                n @ 90..=97 => self.style.foreground = BRIGHT[n as usize - 90],
                39 => self.style.foreground = Color::None,
                n @ 40..=47 => self.style.background = NAMED[n as usize - 40],
                n @ 100..=107 => self.style.background = BRIGHT[n as usize - 100],
                49 => self.style.background = Color::None,
                intro @ (38 | 48) => {
                    let color = match params[i + 1] {
                        5 => {
                            i += 2;
                            Color::Index(params[i] as u8)
                        }
                        2 => {
                            i += 4;
                            Color::Rgb(params[i - 2] as u8, params[i - 1] as u8, params[i] as u8)
                        }
                        other => panic!("unhandled color space {other}"),
                    };
                    if intro == 38 {
                        self.style.foreground = color;
                    } else {
                        self.style.background = color;
                    }
                }
                other => panic!("unhandled SGR parameter {other}"),
            }
            i += 1;
        }
    }
}

// ── driver ──────────────────────────────────────────────────────────────

/// Shared sink, same shape as the presenter tests' — `present` flushes every
/// frame, so `take()` yields exactly one frame's bytes.
#[derive(Clone, Default)]
struct Sink(Rc<RefCell<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Rig {
    presenter: Presenter<Sink>,
    sink: Sink,
    term: SimTerm,
    front: Buffer,
    back: Buffer,
    arena: Graphemes,
}

impl Rig {
    fn new(width: u16, height: u16) -> Self {
        Self::with_options(width, height, EncoderOptions::default())
    }

    fn with_options(width: u16, height: u16, options: EncoderOptions) -> Self {
        let sink = Sink::default();
        Self {
            presenter: Presenter::new(width, height, sink.clone()).with_options(options),
            sink,
            term: SimTerm::new(width, height),
            front: Buffer::new(width, height),
            back: Buffer::new(width, height),
            arena: Graphemes::new(),
        }
    }

    /// Presents `next`, replays the emitted bytes through the SimTerm, and
    /// asserts the simulated screen now equals `next` cell-for-cell.
    fn check(&mut self, next: Buffer, frame: usize) {
        self.back = next;
        self.presenter
            .present(&mut self.front, &self.back, &self.arena)
            .unwrap();
        std::mem::swap(&mut self.front, &mut self.back);

        let bytes = std::mem::take(&mut *self.sink.0.borrow_mut());
        self.term.feed(&bytes);

        let got = self.term.buffer();
        if got != self.front {
            let mut diff = String::new();
            for y in 0..self.front.height() {
                for (x, (t, e)) in got.get_row(y).iter().zip(self.front.get_row(y)).enumerate() {
                    if t != e {
                        diff += &format!("({x}, {y}): terminal {t:?} ≠ expected {e:?}\n");
                    }
                }
            }
            panic!(
                "frame {frame} diverged.\npayload: {:?}\n{diff}",
                String::from_utf8_lossy(&bytes),
            );
        }
    }
}

// tiny deterministic PRNG — no dep needed
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Attribute/color alphabet: unambiguous SGR codes only (see module docs —
/// no UnderlineCurly/UnderlineDouble/RapidBlink/Encircle, whose set codes
/// collide with other attributes' reset codes when parsed back).
fn rand_style(rng: &mut Rng) -> Style {
    const COLORS: [Color; 8] = [
        Color::None,
        Color::Red,
        Color::Green,
        Color::BrightBlue,
        Color::Index(9),
        Color::Index(137),
        Color::Rgb(1, 2, 3),
        Color::Rgb(200, 5, 99),
    ];
    const ATTRS: [Attribute; 8] = [
        Attribute::None,
        Attribute::None,
        Attribute::Bold,
        Attribute::Faint,
        Attribute::Italic,
        Attribute::Underline,
        Attribute::Inverse,
        Attribute::Strikethrough,
    ];
    Style {
        attributes: ATTRS[rng.below(8)] | ATTRS[rng.below(8)],
        foreground: COLORS[rng.below(8)],
        background: COLORS[rng.below(8)],
    }
}

fn rand_single(rng: &mut Rng) -> Cell {
    const CHARS: [char; 8] = ['a', 'b', 'c', 'x', 'y', '.', ':', '~'];
    match rng.below(100) {
        // plain blank — the erasable common case
        0..35 => Cell::EMPTY,
        // styled blank — erasable only when bg-only; fg/attrs must
        // disqualify EL and go through the space-printing path
        35..45 => Cell::EMPTY.replaced(rand_style(rng)),
        _ => {
            let cell = Cell::new(CHARS[rng.below(8)]);
            if rng.below(2) == 0 {
                cell.replaced(rand_style(rng))
            } else {
                cell
            }
        }
    }
}

fn rand_wide(rng: &mut Rng) -> Cell {
    const WIDE: [char; 3] = ['世', '界', '語'];
    let cell = Cell::new(WIDE[rng.below(3)]);
    if rng.below(2) == 0 {
        cell.replaced(rand_style(rng))
    } else {
        cell
    }
}

fn rand_row(rng: &mut Rng, width: usize) -> Vec<Cell> {
    let mut row = Vec::with_capacity(width);
    while row.len() < width {
        if row.len() + 2 <= width && rng.below(100) < 12 {
            row.push(rand_wide(rng));
            row.push(Cell::CONTINUATION);
        } else if rng.below(100) < 12 {
            // a run of one repeated cell — REP/ECH territory
            let cell = rand_single(rng);
            for _ in 0..(2 + rng.below(8)).min(width - row.len()) {
                row.push(cell);
            }
        } else {
            row.push(rand_single(rng));
        }
    }
    row
}

fn rand_rows(rng: &mut Rng, width: usize, height: usize) -> Vec<Vec<Cell>> {
    (0..height).map(|_| rand_row(rng, width)).collect()
}

/// Blank both halves of any wide pair overlapping column `x`.
fn clear_pair(rows: &mut [Vec<Cell>], x: usize, y: usize) {
    if rows[y][x].is_continuation() {
        rows[y][x - 1] = Cell::EMPTY;
    } else if rows[y][x].display_width() == 2 {
        rows[y][x + 1] = Cell::EMPTY;
    }
    rows[y][x] = Cell::EMPTY;
}

/// One random single-cell, wide-pair, or run mutation, keeping pair
/// invariants.
fn poke(rng: &mut Rng, rows: &mut [Vec<Cell>]) {
    let (width, height) = (rows[0].len(), rows.len());
    let y = rng.below(height);
    let x = rng.below(width);
    if x + 1 < width && rng.below(100) < 15 {
        clear_pair(rows, x, y);
        clear_pair(rows, x + 1, y);
        rows[y][x] = rand_wide(rng);
        rows[y][x + 1] = Cell::CONTINUATION;
    } else if rng.below(100) < 20 {
        // a run — dirties several cells at once so the diff sees it whole
        let cell = rand_single(rng);
        for i in 0..(2 + rng.below(8)).min(width - x) {
            clear_pair(rows, x + i, y);
            rows[y][x + i] = cell;
        }
    } else {
        clear_pair(rows, x, y);
        rows[y][x] = rand_single(rng);
    }
}

/// `prev` scrolled up by `by` rows, fresh random rows exposed at the bottom —
/// the shape `ScrollDetection` is built to recognize.
fn scrolled(rng: &mut Rng, prev: &[Vec<Cell>], by: usize) -> Vec<Vec<Cell>> {
    let mut rows = prev.to_vec();
    rows.rotate_left(by);
    let height = rows.len();
    for row in &mut rows[height - by..] {
        *row = rand_row(rng, row.len());
    }
    rows
}

/// `prev` with a run of cells inserted or deleted mid-row on a few rows —
/// the shape the ICH/DCH pre-pass recognizes. Tails are blanked first so
/// insertions usually keep the last column clear (the pre-pass gate);
/// rows where they don't still make honest frames — the detector bails
/// and the ordinary diff paints.
fn shifted(rng: &mut Rng, prev: &[Vec<Cell>]) -> Vec<Vec<Cell>> {
    let mut rows = prev.to_vec();
    let (width, height) = (rows[0].len(), rows.len());
    for _ in 0..1 + rng.below(3) {
        let y = rng.below(height);
        let x = rng.below(width - 1);
        let k = 1 + rng.below((width - x - 1).min(8));
        // Blank enough tail that the cells an insertion rotates into the
        // last columns are clear (pair-safe).
        for i in width - (2 * k).min(width - x)..width {
            clear_pair(&mut rows, i, y);
        }
        clear_pair(&mut rows, x, y);
        if rng.below(2) == 0 {
            // insert k fresh cells at x — the rest shifts right
            let row = &mut rows[y];
            row[x..].rotate_right(k);
            for cell in &mut row[x..x + k] {
                *cell = rand_single(rng);
            }
        } else {
            // delete k cells at x — the rest shifts left, blanks fill in
            if x + k < width {
                clear_pair(&mut rows, x + k, y);
            }
            let row = &mut rows[y];
            row[x..].rotate_left(k);
            row[width - k..].fill(Cell::EMPTY);
        }
    }
    rows
}

fn run_random_frames(seed: u64, width: usize, height: usize, frames: usize) {
    run_random_frames_with(seed, width, height, frames, EncoderOptions::default());
}

fn run_random_frames_caps(
    seed: u64,
    width: usize,
    height: usize,
    frames: usize,
    caps: Capabilities,
) {
    let options = EncoderOptions {
        capabilities: caps,
        ..EncoderOptions::default()
    };
    run_random_frames_with(seed, width, height, frames, options);
}

fn run_random_frames_with(
    seed: u64,
    width: usize,
    height: usize,
    frames: usize,
    options: EncoderOptions,
) {
    let mut rng = Rng(seed);
    let mut rig = Rig::with_options(width as u16, height as u16, options);
    let mut last = vec![vec![Cell::EMPTY; width]; height];

    for frame in 0..frames {
        let kind = if frame == 0 { 0 } else { rng.below(12) };
        let rows = match kind {
            // fresh random screen — full repaints, heavy style traffic
            0 | 1 => rand_rows(&mut rng, width, height),
            // scrolled — exercises DECSTBM/SU + residue painting
            2 | 3 => {
                let by = 1 + rng.below(height / 2);
                scrolled(&mut rng, &last, by)
            }
            // bottom cleared — exercises the ED pre-pass
            4 => {
                let mut rows = last.clone();
                let from = 1 + rng.below(height - 1);
                for row in &mut rows[from..] {
                    row.fill(Cell::EMPTY);
                }
                rows
            }
            // rows shifted mid-line — exercises the ICH/DCH pre-pass
            5 => shifted(&mut rng, &last),
            // leading blanks grown — exercises the EL 1 pre-pass
            6 => {
                let mut rows = last.clone();
                for _ in 0..1 + rng.below(3) {
                    let y = rng.below(height);
                    let n = 6.min(width - 1) + rng.below(width - 6.min(width - 1) + 1);
                    for x in 0..n {
                        clear_pair(&mut rows, x, y);
                    }
                }
                rows
            }
            // sparse mutations — the damage-driven common case: spans,
            // relative moves, backspaces, \r\n, RI
            _ => {
                let mut rows = last.clone();
                for _ in 0..1 + rng.below(14) {
                    poke(&mut rng, &mut rows);
                }
                rows
            }
        };
        last = rows.clone();
        rig.check(Buffer::from_grid(rows), frame);
    }
}

#[test]
fn random_frames_small() {
    // Small screen: bumps into edges (delayed wrap, last row) constantly.
    run_random_frames(0x5EED, 12, 5, 1000);
}

#[test]
fn random_frames_medium() {
    run_random_frames(0xC0FFEE, 40, 12, 500);
}

#[test]
fn random_frames_wide_rows() {
    // Skinny-but-tall and short-but-wide exercise different move planning.
    run_random_frames(0xBADC0DE, 80, 3, 500);
}

#[test]
fn random_frames_no_caps() {
    // A terminal with no optional sequences: no VPA/HPA in move planning,
    // no REP/ECH — every gated path must fall back cleanly.
    run_random_frames_caps(0xD1CE, 24, 8, 400, Capabilities::None);
}

#[test]
fn random_frames_linux_console_caps() {
    // The linux console profile: ECH but no REP — exercises the mixed case.
    run_random_frames_caps(0xFEED, 24, 8, 400, Capabilities::from_term("linux"));
}

#[test]
fn random_frames_relative_inline() {
    // The inline configuration: relative cursor movement only, so no
    // CUP/VPA/HPA can paper over pen drift — the first move must define
    // the origin with CR, `\n` is forced to create rows below
    // `scroll_height`, and scroll detection (absolute DECSTBM regions) is
    // gated off entirely. The strict phantom/OOB asserts do the auditing.
    run_random_frames_with(
        0x1417,
        24,
        8,
        400,
        EncoderOptions {
            relative_cursor: true,
            ..EncoderOptions::default()
        },
    );
}

// ── SimTerm self-checks ─────────────────────────────────────────────────

#[test]
fn sim_prints_and_wraps_state() {
    let mut term = SimTerm::new(3, 2);
    term.feed(b"\x1b[1;1Habc");
    assert!(term.phantom, "printing the last column arms delayed wrap");
    term.feed(b"\x1b[2;1Hx");
    let expected = Buffer::from_grid([
        vec![Cell::new('a'), Cell::new('b'), Cell::new('c')],
        vec![Cell::new('x'), Cell::EMPTY, Cell::EMPTY],
    ]);
    assert_eq!(term.buffer(), expected);
}

#[test]
fn sim_scrolls_within_margins() {
    let mut term = SimTerm::new(2, 4);
    term.feed(b"\x1b[1;1Hab\x1b[2;1Hcd\x1b[3;1Hef\x1b[4;1Hgh");
    // Scroll rows 2-3 (1-based) up by one: cd/ef → ef/blank.
    term.feed(b"\x1b[2;3r\x1b[1S\x1b[r");
    let expected = Buffer::from_grid([
        vec![Cell::new('a'), Cell::new('b')],
        vec![Cell::new('e'), Cell::new('f')],
        vec![Cell::EMPTY, Cell::EMPTY],
        vec![Cell::new('g'), Cell::new('h')],
    ]);
    assert_eq!(term.buffer(), expected);
    assert_eq!((term.x, term.y), (0, 0), "DECSTBM homes the cursor");
}

#[test]
fn sim_wide_overwrite_blanks_the_orphan() {
    let mut term = SimTerm::new(4, 1);
    term.feed("\x1b[1;1H世ab".as_bytes());
    term.feed(b"\x1b[1;1Hx"); // overwrite the head → continuation orphaned
    let expected = Buffer::from_grid([vec![
        Cell::new('x'),
        Cell::EMPTY,
        Cell::new('a'),
        Cell::new('b'),
    ]]);
    assert_eq!(term.buffer(), expected);
}
