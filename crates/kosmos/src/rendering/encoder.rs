use crate::Graphemes;
use crate::rendering::pen::Pen;
use crate::rendering::Command;
use ansi::{
    Capabilities, Color, Control, CostModel, CursorBackward, CursorDown, CursorForward,
    CursorPosition, CursorUp, DECSTBM, DeleteCharacter, EraseCharacter, EraseDisplayToEnd,
    EraseLineToEnd, EraseLineToStart, Escape, Home, HorizontalPositionAbsolute, InsertCharacter,
    InsertLine, Repeat, ReverseIndex, ScrollDown, ScrollUp, SelectGraphicRendition, Style,
    VerticalPositionAbsolute,
};
use geometry::Point;
use maybe::Maybe;
use std::io;
use std::io::Write;

/// Which screen — and therefore which addressing model — frames are
/// presented onto. One value answers the two questions the pipeline keeps
/// asking: *may rows scroll into history?* and *do absolute row addresses
/// mean anything?*
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    /// The alternate screen: a fullscreen surface where every row always
    /// exists, absolute addressing (CUP/VPA/HPA) is exact, and nothing
    /// scrolls into history.
    Alternate,
    /// The primary screen, addressed absolutely. Rows below the deepest
    /// one reached so far don't exist yet and must be created by `\n`
    /// (which may scroll the screen — see `Encoder::scroll_height`).
    #[default]
    Primary,
    /// An inline region on the primary screen: no absolute addressing at
    /// all. The region origin is wherever the first move anchored, and
    /// every movement is planned relative to the tracked pen.
    Inline,
}

impl Screen {
    #[must_use]
    pub fn is_alternate(self) -> bool {
        matches!(self, Screen::Alternate)
    }

    #[must_use]
    pub fn is_inline(self) -> bool {
        matches!(self, Screen::Inline)
    }

    /// Whether absolute addressing (CUP/VPA/HPA) is meaningful here.
    #[must_use]
    pub fn is_absolute(self) -> bool {
        !self.is_inline()
    }
}

#[derive(Clone, Copy)]
pub struct EncoderOptions {
    /// The screen frames are presented onto — decides the addressing model
    /// (inline plans relative-only; no CUP/VPA/HPA) and whether `\n` must
    /// create rows (anywhere but the alternate screen).
    pub screen: Screen,
    /// Whether we have ONLCR mapping enabled: the terminal maps any
    /// newline/linefeed (`\n`) to carriage return + line feed (`\r\n`).
    /// Setting the terminal to raw mode disables ONLCR.
    pub onlcr: bool,
    /// Optional sequences the terminal supports. Defaults to
    /// [`Capabilities::All`] (matches every modern terminal in the static
    /// table); wire [`Capabilities::from_term`] when the session knows
    /// `$TERM`.
    pub capabilities: Capabilities,
}

impl Default for EncoderOptions {
    fn default() -> Self {
        Self {
            screen: Screen::Primary,
            onlcr: false,
            capabilities: Capabilities::All,
        }
    }
}

/// Turns [`Command`]s into the cheapest escape sequences that realize them,
/// tracking the terminal state (cursor position, SGR) needed to do so.
///
/// It models the terminal's screen, so it knows the screen's geometry:
/// `height` decides when `\r\n` would scroll, `width` when printing reaches
/// the delayed-wrap column.
pub struct Encoder {
    /// `None` = unknown (startup, resize, post-scroll) → the next `MoveTo` is
    /// a full CUP (or, in relative mode, a `\r` that *defines* the origin).
    /// A known pen with `x == width` is the delayed-wrap (phantom) state:
    /// printing reached the last column, the row is exact, and the next move
    /// starts with the `\r` every terminal agrees on there.
    pen: Pen,
    height: u16,
    width: u16,
    /// The deepest row `\n` has carried us to — in inline mode, the rows that
    /// exist so far, so downward moves past it are forced through `\n` (the
    /// only sequence that *creates* a row). Starts at 0 and resets to 0
    /// (the reference's `reset()`/`Resize`); irrelevant under the alt screen,
    /// where every row always exists and the forcing arm is gated off.
    scroll_height: u16,
    options: EncoderOptions,
}

impl Encoder {
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            pen: Pen::default(),
            height,
            width,
            scroll_height: 0,
            options: EncoderOptions::default(),
        }
    }

    #[must_use]
    pub fn with_options(mut self, options: EncoderOptions) -> Self {
        self.options = options;
        self
    }

    /// The capability set commands will be encoded under. Pre-passes that
    /// emit *imperative* commands (the shift pre-pass rewrites `prev`
    /// before the encoder runs, so there is no fallback) must gate on this
    /// up front.
    #[must_use]
    pub fn capabilities(&self) -> Capabilities {
        self.options.capabilities
    }

    /// The options this encoder plans under — the presenter consults them
    /// for its own mode gates (scroll detection, the insert-above queue).
    #[must_use]
    pub(crate) fn options(&self) -> &EncoderOptions {
        &self.options
    }

    #[must_use]
    pub(crate) fn width(&self) -> u16 {
        self.width
    }

    #[must_use]
    pub(crate) fn height(&self) -> u16 {
        self.height
    }

    /// Ends inline output — the reference's `Close`: park on the content's
    /// bottom row, reset whatever SGR the last frame left (the shell
    /// inherits the terminal's live style), and break onto a fresh line
    /// below the content, so what follows starts *under* the UI. The pen
    /// is cleared: a later frame re-anchors wherever the cursor then is.
    pub(crate) fn finish(
        &mut self,
        arena: &Graphemes,
        w: &mut (impl io::Write + ansi::Write),
    ) -> io::Result<()> {
        if self.pen.point().is_some() && self.height > 0 {
            self.encode(
                Command::Move {
                    x: 0,
                    y: self.height - 1,
                },
                arena,
                w,
            )?;
        }
        if self.pen.style != Style::default() {
            w.write_escape(SelectGraphicRendition::Diff(
                self.pen.style,
                Style::default(),
            ))?;
        }
        w.write_all(b"\r\n")?;
        self.pen.clear();
        Ok(())
    }

    pub fn encode(
        &mut self,
        cmd: Command,
        arena: &Graphemes,
        w: &mut (impl io::Write + ansi::Write),
    ) -> io::Result<()> {
        match cmd {
            Command::Move { x, y } => {
                let to = Point { x, y };

                let Some(mut from) = self.pen.point() else {
                    if self.options.screen.is_inline() {
                        // Relative/inline mode has no absolute addressing
                        // to recover with. The reference's first-move
                        // branch (`moveCursor`): CR resolves the column,
                        // and the row the cursor happens to be on *defines*
                        // the region origin.
                        w.write_all(&[Control::CR])?;
                        let from = Point { x: 0, y: 0 };
                        if from != to {
                            self.move_to(from, to, w)?;
                        }
                    } else {
                        // NB: CUP is row;column — y first.
                        w.write_escape(CursorPosition(to.y, to.x))?;
                    }
                    self.pen.point = Some(to);
                    return Ok(());
                };

                // Printing through the last column parked the cursor in the
                // delayed-wrap state (`x == width`), where terminals only
                // agree on one movement: CR — the reference's `atPhantom`
                // reset. The row survives, so relative planning does too.
                if from.x >= self.width {
                    w.write_all(&[Control::CR])?;
                    from.x = 0;
                    self.pen.point = Some(from);
                }

                if from == to {
                    return Ok(()); // free — the common case (adjacent spans)
                }

                self.move_to(from, to, w)?;
                self.pen.point = Some(to);
            }
            Command::Style(style) => {
                if self.pen.style != style {
                    w.write_escape(SelectGraphicRendition::Diff(self.pen.style, style))?;
                    self.pen.style = style;
                }
            }
            Command::Grapheme { grapheme, width } => {
                w.write_all(grapheme.as_str(arena).as_bytes())?;
                if let Some(c) = self.pen.as_mut() {
                    // `x == width` marks the delayed-wrap state; the next
                    // `Move` CRs out of it. Spans never print past their
                    // row, so nothing else runs while parked there.
                    c.x = c.x.saturating_add(width).min(self.width);
                }
            }
            Command::EraseCharacter { n, to_eol } => {
                // Producer guarantee (see `Command::Erase`): the next `n`
                // cells in `next` are one blank whose style the pen already
                // wears — EL/ECH (BCE: fill with pen bg) and printing `n`
                // spaces realize the same cells. Pick by cost. EL first when
                // the whole row tail is blank (`to_eol`): it's never beaten
                // and also rewrites the clean tail, self-healing if the
                // screen model ever drifts. ECH must win strictly — spaces
                // double as cursor movement.
                let spaces = usize::from(n);
                let ech = EraseCharacter(spaces);
                if to_eol && EraseLineToEnd.cost() <= spaces {
                    // EL leaves the cursor in place.
                    w.write_escape(EraseLineToEnd)?;
                } else if self.options.capabilities.contains(Capabilities::ECH)
                    && ech.cost() < spaces
                {
                    // So does ECH.
                    w.write_escape(ech)?;
                } else {
                    for _ in 0..n {
                        w.write_all(b" ")?;
                    }
                    if let Some(c) = self.pen.as_mut() {
                        // Same delayed-wrap bookkeeping as `Grapheme`.
                        c.x = c.x.saturating_add(n).min(self.width);
                    }
                }
            }
            Command::Repeat { grapheme, width, n } => {
                // A run of `n` identical cells. REP repeats the *preceding
                // graphic character*, so it's gated to single-byte ASCII
                // (multi-codepoint clusters and wide cells repeat per rune,
                // not per cluster — xterm and friends disagree) and held
                // away from the wrap column, where the repeat interacts
                // with delayed-wrap in terminal-specific ways.
                let s = grapheme.as_str(arena);
                let total = width * n;
                let rep = Repeat(usize::from(n) - 1);
                let fits = self.pen.point().is_some_and(|c| {
                    usize::from(c.x) + usize::from(total) < usize::from(self.width)
                });
                if self.options.capabilities.contains(Capabilities::REP)
                    && s.len() == 1
                    && !s.as_bytes()[0].is_ascii_control()
                    && fits
                    && s.len() + rep.cost() < s.len() * usize::from(n)
                {
                    w.write_all(s.as_bytes())?;
                    w.write_escape(rep)?;
                } else {
                    for _ in 0..n {
                        w.write_all(s.as_bytes())?;
                    }
                }
                if let Some(c) = self.pen.as_mut() {
                    // Same delayed-wrap bookkeeping as `Grapheme` (the REP
                    // arm above never runs into the wrap column, but the
                    // plain fallback may).
                    c.x = c.x.saturating_add(total).min(self.width);
                }
            }
            Command::EraseLineToStart => {
                // BCE: EL 1 fills with the current background; the
                // presenter's rewritten prev assumes Cell::EMPTY.
                self.reset_background(w)?;
                // EL leaves the cursor in place.
                w.write_escape(EraseLineToStart)?;
            }
            Command::InsertCharacter(n) => {
                // BCE: the inserted blanks take the current background.
                self.reset_background(w)?;
                // ICH leaves the cursor in place.
                w.write_escape(InsertCharacter(usize::from(n)))?;
            }
            Command::DeleteCharacter(n) => {
                // BCE: the blanks shifting in from the right margin take
                // the current background (the reference's
                // `updatePen(blank)` before deleteCells).
                self.reset_background(w)?;
                // DCH leaves the cursor in place.
                w.write_escape(DeleteCharacter(usize::from(n)))?;
            }
            Command::EraseDisplayToEnd => {
                // Same BCE invariant as Scroll: erased cells take the
                // current background, and the presenter's rewritten prev
                // assumes Cell::default().
                self.reset_background(w)?;
                // ED leaves the cursor in place.
                w.write_escape(EraseDisplayToEnd)?;
            }
            Command::Scroll(crate::Scroll { top, bottom, by }) => {
                // Invariant (BCE): terminal bg must be default when this
                // executes — exposed lines are erased with the *current*
                // background color, and our rewritten prev assumes
                // Cell::default().
                self.reset_background(w)?;

                w.write_escape(DECSTBM::Some(top, bottom))?;
                if by > 0 {
                    w.write_escape(ScrollUp(by as usize))?;
                } else {
                    w.write_escape(ScrollDown((-by) as usize))?;
                }
                w.write_escape(DECSTBM::None)?;
                // DECSTBM homes the cursor in some terminals; origin-mode
                // semantics vary. Don't model the zoo:
                self.pen.home();
            }
        }

        Ok(())
    }

    /// BCE prep: erase/scroll operations fill exposed cells with the
    /// *current* background — reset it so they erase to default blanks.
    fn reset_background(&mut self, w: &mut (impl io::Write + ansi::Write)) -> io::Result<()> {
        if self.pen.style.background.is_some() {
            let reset = self.pen.style.background(Color::None);
            w.write_escape(SelectGraphicRendition::Diff(self.pen.style, reset))?;
            self.pen.style = reset;
        }
        Ok(())
    }

    /// Cheapest *true* sequence that moves the cursor from a known position.
    /// Deliberately no print-through here — that decision was already made
    /// upstream by Coalesce's `max_gap`; two cost models would fight. (The
    /// reference's `overwrite` mode lives at that layer for us.)
    ///
    /// Translated from cellbuf's `moveCursor` (screen.go): CUP is the
    /// baseline (and taken outright for long hops, `notLocal`); otherwise
    /// three candidate plans are costed — relative movement from where we
    /// are, CR + relative from column 0, and Home + relative from the origin
    /// — and the cheapest is written. Ties keep the earlier method, matching
    /// the reference.
    fn move_to(
        &mut self,
        from: Point,
        to: Point,
        w: &mut (impl io::Write + ansi::Write),
    ) -> io::Result<()> {
        // Method #0: absolute CUP. For long hops relative planning can't
        // realistically win — don't bother.
        let cup = CursorPosition(to.y, to.x);
        if self.options.screen.is_absolute() && not_local(self.width, from, to) {
            return w.write_escape(cup);
        }
        let cup_cost = if self.options.screen.is_inline() {
            usize::MAX
        } else {
            cup.cost()
        };

        // Method #1: relative movement from where we are.
        let rel = self.move_to_relative(from, to);

        // Method #2: CR, then relative movement from column 0.
        let cr = self.move_to_relative(Point { x: 0, y: from.y }, to);

        // Method #3: Home, then relative movement from the origin.
        let home = self.options.screen.is_absolute()
            .then(|| self.move_to_relative(Point { x: 0, y: 0 }, to));

        let rel_cost = rel.0.cost() + rel.1.cost();
        let cr_cost = 1 + cr.0.cost() + cr.1.cost();
        let home_cost = home
            .as_ref()
            .map_or(usize::MAX, |(y, x)| Home.cost() + y.cost() + x.cost());

        let min = cup_cost.min(rel_cost).min(cr_cost).min(home_cost);
        if min == cup_cost {
            w.write_escape(cup)
        } else if min == rel_cost {
            let (y, x) = rel;
            w.write_escape(y)?;
            w.write_escape(x)
        } else if min == cr_cost {
            let (y, x) = cr;
            w.write_all(&[Control::CR])?;
            w.write_escape(y)?;
            w.write_escape(x)
        } else {
            let (y, x) = home.unwrap();
            w.write_escape(Home)?;
            w.write_escape(y)?;
            w.write_escape(x)
        }
    }

    /// Plans the cheapest *relative* cursor movement `from` → `to`, one
    /// [`Plan`] per axis (y first — the y step can reset the column under
    /// ONLCR, which the x step must see). Translated from cellbuf's
    /// `relativeCursorMove` (screen.go); returns a plan instead of writing so
    /// [`move_to`](Self::move_to) can cost whole alternatives against each
    /// other before anything hits the wire.
    ///
    /// Not translated (yet): hard-tab movement (needs a `TabStops` model +
    /// capability gating) and cell-overwrite movement (needs buffer access —
    /// for us that trade-off lives upstream in Coalesce).
    ///
    /// Faithful quirk kept from the reference: choosing `\n` bumps
    /// `scroll_height` at *plan* time, even if the plan is then discarded.
    /// Harmless today — every candidate plan within one `move_to` targets the
    /// same row, so they all bump it identically.
    fn move_to_relative(&mut self, mut from: Point, to: Point) -> (Plan, Plan) {
        let mut y_step = Plan::None;
        if to.y != from.y {
            if self.options.capabilities.contains(Capabilities::VPA)
                && self.options.screen.is_absolute()
            {
                y_step = Plan::Vpa(VerticalPositionAbsolute(to.y));
            }

            if to.y > from.y {
                let n = to.y - from.y;
                let cud = CursorDown(n);
                if y_step.is_none() || cud.cost() < y_step.cost() {
                    y_step = Plan::Cud(cud);
                }
                // `\n` is one byte per line — and in inline mode the only way
                // to *create* rows below everything drawn so far.
                let should_scroll = !self.options.screen.is_alternate() && to.y >= self.scroll_height;
                if should_scroll || (to.y < self.height && usize::from(n) < y_step.cost()) {
                    // TODO: Ensure we're not unintentionally scrolling the screen down.
                    y_step = Plan::Newlines(n);
                    self.scroll_height = self.scroll_height.max(to.y);
                    if self.options.onlcr {
                        from.x = 0; // the terminal turns each \n into \r\n
                    }
                }
            } else {
                let n = from.y - to.y;
                let cuu = CursorUp(n);
                if y_step.is_none() || cuu.cost() < y_step.cost() {
                    y_step = Plan::Cuu(cuu);
                }
                if n == 1 && from.y - 1 > 0 {
                    // Two bytes, beats everything above. The guard keeps us
                    // off row 0, where RI at the top margin scrolls down.
                    // TODO: Ensure we're not unintentionally scrolling the screen up.
                    y_step = Plan::ReverseIndex;
                }
            }
        }

        let mut x_step = Plan::None;
        if to.x != from.x {
            if self.options.capabilities.contains(Capabilities::HPA)
                && self.options.screen.is_absolute()
            {
                x_step = Plan::Hpa(HorizontalPositionAbsolute(to.x));
            }

            if to.x > from.x {
                let cuf = CursorForward(to.x - from.x);
                if x_step.is_none() || cuf.cost() < x_step.cost() {
                    x_step = Plan::Cuf(cuf);
                }
            } else {
                let n = from.x - to.x;
                let cub = CursorBackward(n);
                if x_step.is_none() || cub.cost() < x_step.cost() {
                    x_step = Plan::Cub(cub);
                }
                // The reference gates this on an opt-in Backspace option; BS
                // is universal, so we always consider it (strictly cheaper
                // only — that's n ≤ 2, or n = 3 vs. HPA/CUB's 4).
                if usize::from(n) < x_step.cost() {
                    x_step = Plan::Backspaces(n);
                }
            }
        }

        (y_step, x_step)
    }

    /// Writes `lines` into the scrollback *above* an inline session's rows —
    /// the flush half of the reference's `InsertAbove`/`queueAbove`
    /// (screen.go `render`). From the bottom row, `\n` × k scrolls
    /// everything up k lines (the top rows leave through the top of the
    /// screen into history); the cursor then climbs to where the content's
    /// top row landed, IL re-opens k rows there — pushing the content back
    /// where it was — and the queued lines fill them, each sealed with an
    /// explicit `\r\n` (ONLCR-proof), which walks the cursor back down to
    /// the content origin. Net effect: the screen is untouched (the
    /// caller's `prev` stays valid, nothing repaints) with `lines`
    /// deposited above it.
    ///
    /// Only meaningful without the alt screen (there is no "above" to
    /// deposit into) — the presenter's queue gates on that. Each line must
    /// occupy exactly one row (the presenter truncates on push), or the
    /// cursor bookkeeping below drifts.
    pub(crate) fn insert_above(
        &mut self,
        lines: &[String],
        arena: &Graphemes,
        w: &mut (impl io::Write + ansi::Write),
    ) -> io::Result<()> {
        if lines.is_empty() || self.height == 0 {
            return Ok(());
        }
        let k = u16::try_from(lines.len()).unwrap_or(u16::MAX);

        // BCE for the scroll the `\n`s cause, and a clean slate for the
        // caller's line content.
        if self.pen.style != Style::default() {
            w.write_escape(SelectGraphicRendition::Diff(
                self.pen.style,
                Style::default(),
            ))?;
            self.pen.style = Style::default();
        }
        self.encode(
            Command::Move {
                x: 0,
                y: self.height - 1,
            },
            arena,
            w,
        )?;
        for _ in 0..k {
            w.write_all(&[Control::LF])?;
        }
        w.write_escape(CursorUp((self.height - 1).saturating_add(k)))?;
        w.write_escape(InsertLine(usize::from(k)))?;
        for line in lines {
            w.write_all(line.as_bytes())?;
            w.write_all(b"\r\n")?;
        }
        // The lines were caller content — the SGR they left behind is
        // unknowable, so re-ground the model with a full reset.
        w.write_escape(SelectGraphicRendition::Reset)?;
        self.pen.style = Style::default();
        // The `\r\n`s walked the cursor back down onto the content's top
        // row: the pen ends *known* at the origin (this is what lets an
        // inline session keep rendering relatively afterwards).
        self.pen.point = Some(Point { x: 0, y: 0 });
        Ok(())
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.scroll_height = 0;
        // A resize reflows/moves screen content in terminal-specific ways;
        // the tracked position is no longer trustworthy.
        self.pen.home();
    }

    /// Terminal resize under [`Screen::Inline`] — unlike [`resize`](Self::resize)
    /// the pen survives: with no absolute addressing, the tracked position is
    /// the *only* anchor tying logical row 0 to a screen row. Forgetting it
    /// would make the next frame's first move re-define the origin at whatever
    /// row the cursor happens to be on — the region's bottom row — shifting
    /// the region down and leaving a stale copy behind on every resize event.
    /// The reference (`Screen.Resize`) likewise keeps `s.cur` and only resets
    /// `scrollHeight`.
    ///
    /// The *column*, though, is untrustworthy: terminals clamp it into the
    /// new width, and reflowing ones move it with the rewrapped text —
    /// planning CUB/CUF from a stale column paints the next frame at a
    /// horizontal offset. Unlike the row, the column has an absolute
    /// recovery that works everywhere: CR. Parking the kept pen at
    /// `x == width` (the delayed-wrap state) makes the next `Move` open
    /// with exactly that CR — same mechanism, same guarantee. The row
    /// remains best-effort on terminals that reflow (artifacts accepted,
    /// as everywhere inline).
    pub(crate) fn resize_inline(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.scroll_height = 0;
        if let Some(point) = self.pen.point.as_mut() {
            point.x = width;
        }
    }

    /// Inline content growth/shrink — the terminal wasn't resized, our
    /// region was: unlike [`resize`](Self::resize) the pen survives, and
    /// so does `scroll_height` (rows created on the terminal don't stop
    /// existing when the content shrinks past them; re-entering them later
    /// needs no `\n`).
    pub(crate) fn fit_height(&mut self, height: u16) {
        self.height = height;
    }

    pub fn clear(&mut self) {
        self.pen.clear();
    }
}

/// Whether the hop is too long for relative-move planning to plausibly beat
/// a plain CUP (~8 bytes): targets near either margin stay "local" (CR/BS/`\n`
/// get there in one or two bytes), everything else is measured by taxicab
/// distance. The reference's `notLocal`.
fn not_local(cols: u16, from: Point, to: Point) -> bool {
    // The typical distance for a CUP sequence. Anything less is local.
    const LONG_DIST: u16 = 8 - 1;
    to.x > LONG_DIST
        && to.x < cols.saturating_sub(1 + LONG_DIST)
        && from.y.abs_diff(to.y) + from.x.abs_diff(to.x) > LONG_DIST
}

/// One axis of a planned cursor move: the candidate that won its axis's cost
/// comparison, held as a value (not bytes) so whole plans stay comparable.
enum Plan {
    /// Nothing to do on this axis — a finished plan's `None` costs 0; during
    /// planning it means "no candidate yet" (guarded via [`Plan::is_none`]).
    None,
    Vpa(VerticalPositionAbsolute),
    Hpa(HorizontalPositionAbsolute),
    Cud(CursorDown),
    Cuu(CursorUp),
    Cuf(CursorForward),
    Cub(CursorBackward),
    /// `\n` × n — never chosen when it could reach past the last row.
    Newlines(u16),
    /// `\b` × n
    Backspaces(u16),
    /// ESC M — one line up.
    ReverseIndex,
}

impl Plan {
    fn is_none(&self) -> bool {
        matches!(self, Plan::None)
    }
}

impl CostModel for Plan {
    fn cost(&self) -> usize {
        match self {
            Plan::None => 0,
            Plan::Vpa(c) => c.cost(),
            Plan::Hpa(c) => c.cost(),
            Plan::Cud(c) => c.cost(),
            Plan::Cuu(c) => c.cost(),
            Plan::Cuf(c) => c.cost(),
            Plan::Cub(c) => c.cost(),
            Plan::Newlines(n) | Plan::Backspaces(n) => usize::from(*n),
            Plan::ReverseIndex => ReverseIndex.cost(),
        }
    }
}

impl Escape for Plan {
    fn escape(&self, w: &mut dyn io::Write) -> io::Result<()> {
        match self {
            Plan::None => Ok(()),
            Plan::Vpa(c) => c.escape(w),
            Plan::Hpa(c) => c.escape(w),
            Plan::Cud(c) => c.escape(w),
            Plan::Cuu(c) => c.escape(w),
            Plan::Cuf(c) => c.escape(w),
            Plan::Cub(c) => c.escape(w),
            Plan::Newlines(n) => {
                for _ in 0..*n {
                    w.write_all(&[Control::LF])?;
                }
                Ok(())
            }
            Plan::Backspaces(n) => {
                for _ in 0..*n as usize {
                    w.write_all(&[Control::BS])?;
                }
                Ok(())
            }
            Plan::ReverseIndex => ReverseIndex.escape(w),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An 80×24 alt-screen encoder with a known cursor at `from` — the
    /// planning tests below are about *choosing* between movements on a
    /// screen where every row already exists; the inline forcing (`\n`
    /// creates rows) is tested separately.
    fn encoder(from: (u16, u16)) -> Encoder {
        let mut e = Encoder::new(80, 24).with_options(EncoderOptions {
            screen: Screen::Alternate,
            ..EncoderOptions::default()
        });
        e.pen.point = Some(Point {
            x: from.0,
            y: from.1,
        });
        e
    }

    fn moved(e: &mut Encoder, to: (u16, u16)) -> String {
        let mut w = Vec::new();
        let arena = Graphemes::new();
        e.encode(Command::Move { x: to.0, y: to.1 }, &arena, &mut w)
            .unwrap();
        assert_eq!(e.pen.point(), Some(Point { x: to.0, y: to.1 }));
        String::from_utf8(w).unwrap()
    }

    #[test]
    fn straight_down_is_bare_newlines() {
        // Column 0 → column 0: no CR needed, \n is 1 byte/line.
        assert_eq!(moved(&mut encoder((0, 0)), (0, 2)), "\n\n");
    }

    #[test]
    fn next_line_from_mid_row_is_crlf() {
        // The CR-prefixed plan beats HPA/CUB for reaching column 0.
        assert_eq!(moved(&mut encoder((5, 0)), (0, 1)), "\r\n");
    }

    #[test]
    fn newlines_lose_to_cud_when_too_many() {
        // 20 × \n (20 bytes) loses to CUD ("\x1b[20B", 5 bytes); VPA
        // ("\x1b[22d", 5) ties CUD and was assigned first, so it stays.
        assert_eq!(moved(&mut encoder((0, 1)), (0, 21)), "\x1b[22d");
    }

    #[test]
    fn one_line_up_is_reverse_index() {
        assert_eq!(moved(&mut encoder((3, 5)), (3, 4)), "\x1bM");
    }

    #[test]
    fn reverse_index_avoids_the_top_margin() {
        // RI onto row 0 could scroll if we were already at the margin —
        // the guard falls back to CUU.
        assert_eq!(moved(&mut encoder((3, 1)), (3, 0)), "\x1b[A");
    }

    #[test]
    fn carriage_return_reaches_column_zero() {
        assert_eq!(moved(&mut encoder((50, 3)), (0, 3)), "\r");
    }

    #[test]
    fn long_hops_are_a_plain_cup() {
        assert_eq!(moved(&mut encoder((0, 0)), (40, 20)), "\x1b[21;41H");
    }

    #[test]
    fn home_plus_newline_beats_cup_near_the_origin() {
        // 3 (home) + 1 (\n) beats CUP's 6 from anywhere.
        assert_eq!(moved(&mut encoder((60, 20)), (0, 1)), "\x1b[H\n");
    }

    #[test]
    fn short_left_moves_are_backspaces() {
        assert_eq!(moved(&mut encoder((6, 2)), (4, 2)), "\x08\x08");
    }

    #[test]
    fn same_row_ties_prefer_absolute() {
        // HPA and CUF both cost 4 here; the absolute candidate was assigned
        // first and survives the strictly-cheaper comparison (self-healing
        // if our position model ever drifts).
        assert_eq!(moved(&mut encoder((0, 2)), (5, 2)), "\x1b[6`");
    }

    // ── inline mode groundwork ──────────────────────────────────────────

    /// An 80×24 encoder in the true inline configuration — no alt screen
    /// (so `scroll_height` is live) and relative cursor movement only (so
    /// no absolute sequence can paper over the row bookkeeping) — with a
    /// known cursor at `from`.
    fn inline_encoder(from: (u16, u16)) -> Encoder {
        let mut e = Encoder::new(80, 24).with_options(EncoderOptions {
            screen: Screen::Inline,
            ..EncoderOptions::default()
        });
        e.pen.point = Some(Point {
            x: from.0,
            y: from.1,
        });
        e
    }

    #[test]
    fn inline_moves_below_scroll_height_force_newlines() {
        // Rows below `scroll_height` don't exist yet — `\n` must create
        // them even though CUD would be half the bytes.
        let mut e = inline_encoder((0, 1));
        assert_eq!(moved(&mut e, (0, 9)), "\n".repeat(8));
        // ... which bumps scroll_height: moving back up and down again
        // stays within created rows, so ordinary cost planning resumes
        // (CUU/CUD at 4 bytes beat the runs of \n).
        assert_eq!(moved(&mut e, (0, 2)), "\x1b[7A");
        assert_eq!(moved(&mut e, (0, 7)), "\x1b[5B");
    }

    #[test]
    fn onlcr_newline_resets_the_column() {
        // Under ONLCR the terminal turns each \n into \r\n, so a plan that
        // chooses newlines must re-reach the column from 0...
        let mut e = inline_encoder((5, 0));
        e.options.onlcr = true;
        assert_eq!(moved(&mut e, (5, 1)), "\n\x1b[5C");
        // ...while raw mode (ONLCR off) keeps the column through \n.
        assert_eq!(moved(&mut inline_encoder((5, 0)), (5, 1)), "\n");
    }

    #[test]
    fn phantom_wrap_exits_with_cr_not_cup() {
        // Printing through the last column parks the cursor in the
        // delayed-wrap state; the next move CRs out of it and plans
        // relatively — the row survived, no CUP needed.
        let mut e = encoder((79, 0));
        let arena = Graphemes::new();
        let mut w = Vec::new();
        let g = crate::Cell::new('a').grapheme();
        e.encode(
            Command::Grapheme {
                grapheme: g,
                width: 1,
            },
            &arena,
            &mut w,
        )
        .unwrap();
        assert_eq!(e.pen.point(), Some(Point { x: 80, y: 0 }));
        e.encode(Command::Move { x: 0, y: 1 }, &arena, &mut w)
            .unwrap();
        assert_eq!(String::from_utf8(w).unwrap(), "a\r\n");
        assert_eq!(e.pen.point(), Some(Point { x: 0, y: 1 }));
    }

    #[test]
    fn relative_mode_unknown_pen_resolves_with_cr() {
        // No absolute addressing in relative/inline mode: the first move
        // CRs to column 0 and *defines* the current row as the origin
        // (the reference's first-move branch), then plans relatively.
        let mut e = Encoder::new(80, 24).with_options(EncoderOptions {
            screen: Screen::Inline,
            ..EncoderOptions::default()
        });
        let s = moved(&mut e, (3, 2));
        assert_eq!(s, "\r\n\n\x1b[3C");
    }
}
