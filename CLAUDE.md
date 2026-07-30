# CLAUDE.md

A living document that documents the project's modules as they get worked on.
Deferred ideas and their rationale live in `NEXT.md`.

## `ansi`

### `ansi::events`

Terminal *input*: bytes → `Event` decoding plus the TTY/signal listener.

- `core/` — the `Event` model: `Key(KeyEvent)` (`Code` + `KeyKind::{Up,Down}` + `Meta` bitflags + `repeat`), `Pointer`, `Scroll`, `Resize`, `Focus`/`Blur`, `ColorScheme`, and a not-yet-finalized `Sequence` variant. Key codes use nested enums for groups: `Code::Media(MediaCode)`, `Code::Keypad(KeypadCode)`, `Code::Modifier(ModifierCode)`. `KeyEvent` deliberately has no `text` field.
- `decoder.rs` + `decode/` — translated from charm's `ultraviolet` Go decoder (the `.go` reference file is no longer in-tree). Presses are `KeyKind::Down`; kitty "release"/"repeat" map to `KeyKind::Up` / `repeat: true`. Sequences we recognize but have no `Event` variant for (cursor-position reports, device attributes, mode reports, paste markers, OSC color/clipboard replies, DCS capability/version replies, kitty graphics, window ops) are consumed but yield no event; their translated decode logic is preserved under `#[cfg(any())]` blocks tagged `@RESTORE(...)` so restoring a variant is a matter of deleting the attribute.

  CSI/DCS parameters are the crate-canonical `models/parameters` types (see that section) — the decoder no longer carries its own params implementation. `scan_prologue` (`internals/scan_csi.rs`, shared by CSI and DCS via an `entry_state` argument) drives the crate's VT state machine and feeds a `ParametersAccumulator`; `Prologue::Done` hands back a stack-allocated `ParametersArray` preserving omitted params as `Param::None` (the reference decoder defaults omitted params per position: an omitted kitty modifier means 1, an omitted mode-report value -1). Parse fns read via the `Parameterized` trait: `main_or(i, d)` / `main(i)` for main parameters (the former `get_or`/`explicit`), `count()` for the main-parameter count, `sub_or(i, j, d)` / `has_subs(i)` for the kitty event-type subparams, `param_groups()` for the kitty component walk.

  Three API tiers: `decode(buf, flags, more) -> Decoded` (`Event {len, event}` / `Consumed {len}` / `Incomplete`) is the primitive; `events`/`events_with`/`Events<'a>` are the batch tier (`more = false`, never `Incomplete` — a lone ESC is the Escape key, `ESC [` is alt+[); `Decoder` is the streaming tier (feed/`decode(more)`, carry buffer holds a mid-sequence tail until more input or an eager `decode(false)` flush). Internally the parsers keep the reference's `(usize, Option<Event>)` tuple shape and thread `more: bool`; on non-empty input `(0, None)` is the incomplete signal, only ever returned when `more` is true (documented on `decode_inner`). Known accepted trade-off: a *multi-codepoint* grapheme (ZWJ/flag) split across feeds decodes in pieces; codepoint splits heal (see `streaming_splits_clusters_at_codepoints`).
- `listener.rs` — poll-based TTY + SIGWINCH listener driving a streaming `Decoder`. Two gotchas learned the hard way: the `polling` crate is **one-shot** (re-arm each fd with `poller.modify` after delivery or the next wait blocks forever), and a held-back tail is flushed as final input after `ESCAPE_GRACE` (50ms) — that's how a lone ESC becomes the Escape key without misreading split sequences arriving over slow transports. `Waker` (from `listener.waker()`) wakes a blocked `poll` from another thread; `poll` returning `Ok(false)` means timeout-or-waker (spurious-wake semantics, callers re-check their own state). Verified end-to-end under a Python PTY harness (split CSI, split UTF-8, lone ESC, quit).

## `terminal`

### `terminal.rs` (`TerminalSession`, `SessionOptions`)

The terminal *session*: `TerminalSession::new(options)` applies raw mode +
the mode stack (alt screen 1049, cursor visibility, mouse 1002+1006, focus
1004, bracketed paste 2004) via `tty()` (stdout-if-tty, fallback
`/dev/tty`, in `tty.rs`), and the RAII `TerminalSession` undoes it all in
reverse order on drop **and** via a process-wide panic hook that restores
the screen *before* the default hook prints — so panic messages land on
the primary screen, which `Drop` alone can't guarantee (it runs after the
print, and never under `panic = "abort"`).

Exclusivity (only one session at a time) is a `SessionLock` guarding a
static `AtomicBool`, acquired in `new` and released in `Drop`. It is
**deliberately not `Clone`**: an earlier revision derived `Clone` on it (and
on `TerminalSession` as a whole, to stash a copy in the panic-hook slot),
which silently breaks exclusivity — a cloned guard is a second guard that
independently flips the atomic back to unlocked when *it* drops, so
opening a second session after the first legitimately ended could trigger
a stray drop of the first session's stale clone, re-running its teardown
escape codes over the second session's freshly-applied state. (Caught via
a Python PTY test that opens two sessions back-to-back in one process and
asserts each mode is toggled exactly once — see
`examples/sequential.rs`.)

The data the panic hook actually needs (the original termios + which modes
were set — not reconstructible statelessly, unlike the mode-reset escape
codes themselves) lives in `PanicRestore`, published to a static `PanicSlot`
on every `new()`. `restore_now()` — called from `Drop`, an explicit
`cleanup()`, and the panic hook — does `PanicSlot::lock().take()`, so
whichever caller gets there first performs the restore and every other
caller sees `None`: idempotent by construction, no separate `done` flag
needed. `PanicRestore` deliberately holds no `SessionLock`, so publishing it
never grants a second exclusivity claim. (`utils::slot!` gained a `no_get`
macro arm for this — `PanicRestore` holds a `File`, which isn't `Clone`, and
the macro's default `get()` method requires `$t: Clone` unconditionally
even if never called, since Rust checks `where` bounds on non-generic
inherent methods eagerly.)

`TerminalSession` is also the session's `io::Write`; `as_inner()` hands out
an independent dup'd-fd handle for a `Runtime`. Capability detection/
negotiation is deliberately **not** wired in yet (open decision — the query
replies are exactly the sequences the event decoder currently
consumes-and-drops under `@RESTORE`).

`raw_mode.rs` exposes free `enable_raw`/`disable_raw` functions (used by
`TerminalSession`) plus the lower-level standalone `RawModeGuard`; historically
`RawModeGuard` saved-and-restored termios but never actually called
`make_raw()` — fixed; if raw mode "suddenly" changes behavior somewhere,
that's why.

## `program` (`Program<Context>`, `Tick`, `Render`)

The composition layer above `kosmos::Runtime`: `Program` owns `TerminalSession`
(session) + `Listener` (events) + `ProgramRuntime<Context>`
(= `Runtime<Context, BufWriter<File>>`). Field order **is** drop order:
runtime (flushes its writer) before terminal (leaves the alt screen), or a
buffered frame splatters onto the primary screen. `Program` also has an
explicit `Drop`: it calls `runtime.finish()` (inline park-below-content;
fullscreen no-op) *before* the fields drop, while the writer is alive and
the session hasn't restored its modes yet.

Two front doors: `Program::fullscreen()` (default `SessionOptions`) and
`Program::inline()` (`alternate_screen(false)`). `new(options)` derives
everything from `alternate_screen`: `false` ⇒ an inline session —
`Runtime::inline` + `EncoderOptions { screen: Screen::Inline, .. }`
(inline rows have no absolute addresses; see the runtime and presenter
sections for the machinery).

`run(update)` is the damage-driven loop: block on events, drain the whole
burst through `update` (a paste is one frame, not hundreds), render once
if any event returned `Tick::Draw`, exit on `Tick::Quit`. `Resize` is
applied to the runtime *before* the app sees the event and always redraws
(`dispatch` merges an implicit `Tick::Draw`). The `Render` trait exists only
because each mode's `render()` is an inherent method on a concrete
`Runtime` impl — a program-local trait keeps `Program` generic over
`RuntimeContext`. `wait()` + `waker()` are the manual-loop/injection seam
(app-level messages, and later the Elm-style command executor).

`examples/events.rs` is the port of `ui/examples/events.rs` — same demo,
minus the stdin thread, the 33ms sleep cadence, and the manual cleanup.
`examples/inline.rs` is the inline showcase: type to grow the region,
Enter to `insert_above` the line into the scrollback, Escape to quit with
the prompt resuming below the UI.

## `kosmos`

**Naming (post style/layout straightening)**: `kosmos::Style` is the
element *property* set (display/flex/padding + the inheritable inline
group) — formerly `Layout`; `kosmos::Layout` is the *computed* geometry
(taffy cache + finalized boxes + the paint-side text-layout cache,
`computation/layout.rs`) — formerly `LayoutComputation`; `Stylize` is the
builder trait (`style()`/`style_mut()` + the tailwind-ish sugar) —
formerly `Layouted`. `Element.style` is the field; `Document::layout(id)`/
`layout_mut(id)` read computed geometry; `Document::map_style` maps the
property set. `ansi::Style` (the SGR cell style) stays distinct and is
spelled "sgr" in kosmos API names where both appear:
`DrawingContext::apply_style(&kosmos::Style)` vs `apply_sgr(ansi::Style)`.

### `runtime` (`Runtime`, `Document`)

`Document` mutations that can change geometry (`set`, `map`,
`insert_at`, `move_to`) must call `mark_dirty(id)`, which clears the taffy
cache and marks `Dirty::All` for the node *and its ancestors* (taffy
caches by subtree, so parents embed a child's old measurements — `set`
without it repaints new text clipped to the old layout box; `move_to` also
dirties the old parent chain).

`Runtime<Context, W>` is generic over the *retained* per-mode state
(`RuntimeContext`): `Document<'a>` for retained mode, the unit marker
`Canvas` for immediate mode (aliases `DocumentRuntime`/`CanvasRuntime`).
The generic slot holds what survives between frames — never a
`BufferDrawingContext`, which is a per-frame borrow of the runtime's own
back buffer + arena and is minted fresh from `&mut self`
(`Runtime<Canvas, _>::context() -> BufferDrawingContext<'_>`); storing one
would make the struct self-referential. Each mode has its own `render()`
on its concrete impl block (document: validate → layout → paint → present;
canvas: validate → present); `validation()` on invalidate does both
`context.invalidate()` and `front.clear()` so a full relayout also forces
a full redraw on the wire.

`Runtime` is the single owner of viewport size (`Runtime::size: Size`, in
cells) and the frame pipeline: `Document` (tree of styled elements) →
`DoubleBuffer` (painted cells) → `Presenter` (diffed escape codes on the
wire). `Document` knows nothing about the viewport — it's handed a `Space`
each layout pass and lays out into whatever that implies.

Pipeline, in order, matching the method names:

- `compute_layout()` — lays the document out against `self.size`.
- `paint()` — clears the back buffer, paints the document into it via
  `BufferDrawingContext`. The clear is load-bearing: after the swap the
  back buffer holds the frame from *two* frames ago, and painting over it
  leaves residue wherever the document covers fewer cells than it did
  then (this doc claimed the clear long before the code did it — the
  missing clear was caught on an inline PTY run as a shrinking span's
  old tail lingering on screen).
- `present()` — diffs back against front through `Presenter::present`,
  writes + flushes the frame, then swaps (front now holds what's on screen).
- `render()` = the three above, plus: if `invalidate()` was called since the
  last render, force a full relayout first (clears taffy's layout cache via
  `Document::invalidate`, which walks every node and does
  `computed.cache.clear(); computed.mark(Dirty::All)`).

Root sizing: `Document::new()` sizes the root `Length::MAX` on both axes (so
it fills whatever `Space` it's laid out against by default) — **not**
auto/shrink-wrap against a definite axis; against an *indefinite* one
(`Available::Max`, the inline vertical constraint) the percentage falls
back to auto, which is what makes inline shrink-wrap for free. Layout size vs. layout constraint are two different knobs:
`Length` (`Element::size`/`width`/`height`, in `layout/layout_values.rs`) is a
style property resolved against the parent; `Space`/`Available`
(`Runtime::size`, in `layout/layout_values.rs`) is the constraint the layout
pass is run under (`Available::Pixel(n)` / `Min` / `Max`, mirroring taffy's
`AvailableSpace`). Fullscreen mode uses `Space::from(runtime.size)`
(definite on both axes); inline mode uses
`Space::new(width, Available::Max)` and reads the computed root height
back out (`Bounded::max_y` on the root's `Computed`).

**Inline mode** (`Runtime::inline(width, height, w)`, `inline:
Option<u16>` = content rows): the frame is a region growing at the
prompt; `size` stays the *terminal* viewport (layout width + height cap)
while the buffers and presenter track the content height. The ergonomic
core: the default root is `Length::MAX = Percent(1.0)`, and a percentage
resolved against `Available::Max` (indefinite) falls back to auto — so
the stock document *shrink-wraps* in inline mode with zero configuration.
Each document `render()` re-derives the height from layout and calls
`fit_height`: `Presenter::fit_height` (gentle, unlike `resize` — pen and
`scroll_height` survive since the *terminal* didn't change; shrinking
first emits Move + ED below the new bottom, the reference's
`partialClear`) plus a content-preserving `Buffer::resize` (grown rows
are blank, exactly what the terminal's freshly created rows will be).
Canvas runtimes declare their height via `set_content_height`.

**Inline overflow** (content taller than the terminal): the region pins to
the terminal height and shows the content's *bottom* rows — `Runtime::
scroll` (read via `scroll_offset()`) is how many content rows sit above
the visible window. The paint path handles it: the full content paints
into the `overflow` scratch buffer (allocated only once content first
overflows) and the visible window `scroll..` is copied into the back
buffer, so presenter/encoder never learn the content was taller. The
offset is re-derived every `render()` (bottom-anchored policy lives in
`render`, not in paint — user-controlled scrolling is a NEXT.md item).
Canvas runtimes still clamp (also NEXT.md).
`Runtime::finish` (inline only; `Program` calls it unconditionally on
drop) parks the cursor on a fresh line below the content — Move to the
bottom row, SGR reset, `\r\n` — so the shell resumes *under* the UI and
the frames stay in the scrollback. Inline `resize()`: width change or a
cap cutting into the content → clamp + `Presenter::resize_inline` +
invalidate (pen-preserving — see the Encoder paragraph; artifacts after
a reflow are accepted, as in the reference); height-only growth of the
cap is free. Integration tests live in `runtime.rs`; the `inline`
example + a PTY script verify the wire end-to-end (no 1049/CUP/VPA/HPA,
IL dance on insert_above, final `\r\n`).

`resize()`/`clear()` on `Runtime` are one-stop: they propagate through
`DoubleBuffer` + `Presenter` + `Document` and call `invalidate()` so the next
`render()` picks it up — no separate "did you remember to relayout"
bookkeeping needed at call sites.

### `buffer::index` (`BufferIndex` + `Ext`/`Many`/`Iter`)

One trait family maps every index shape (`usize`, `Point`, `(x, y)` tuples,
`Row`, all `Range` kinds) onto the flat `Vec<Cell>`. Bounds rule (enforced by
`BufferIndex::in_bounds`, a grid-level pre-check run by `get`/`get_mut`/
`index`/`index_mut` and the `get_many*` tier before the flat slice lookup):
**points and inclusive-range endpoints name cells** (`x < width && y <
height` — a point past the row edge is rejected, since its flat `y*width+x`
would otherwise silently alias into the next row); **half-open ranges are
flat spans** whose endpoints are linear positions and may sit on the
one-past-the-end boundary — `Point { x: width, y }` is the exclusive row end
`set_line` builds, so `Range` endpoints must *not* be grid-checked. So
`Point{0,0}..=Point{200,100}` on a 200×100 buffer is out of bounds (last cell
is `(199, 99)`); `Point{0,0}..Point{200,0}` is row 0. `PointLike<i32>`/
`PointLike<usize>` coordinates convert with *saturation* to `u16::MAX`
(always out of bounds since bounds are exclusive) — they used to truncate
with `as u16`, so `(65_536, 0)` wrapped to `(0, 0)` and read a real cell.
Tests live inline in `index.rs`.

The shared text engine (`layout/text/mod.rs`): *both* measurement
(`measure_runs`, called under taffy) and paint (`Document::paint_runs`)
run `layout_text(runs, wrap, tab_width) -> TextLayout` — identical line
breaks by construction, no cached line layout to invalidate (paint just
re-runs the engine at the final content-box width; taffy caches the
measure side). Line breaking is UAX #14 (`unicode-linebreak`, whose
`linebreaks()` yields the offset where the *next* line starts, always
ending `(len, Mandatory)`); `TextWrap::{None,Width,MinContent}` map to
max-content / definite / min-content. Output is `TextFragment`s — `(run
index, byte range, x, width)` — so styled multi-run text maps each placed
slice back to its source span; fragments never contain tabs or controls
(the engine splits around them; tabs advance to tab stops, `\n` is a hard
break) and never cross run boundaries. `grapheme_cell_width` is the one
canonical width policy. Whitespace is pre-wrap-like: trailing whitespace
*hangs* at a soft wrap (excluded from line width, so alignment is
correct) but *counts* at hard breaks/end-of-text (`Span(" ")` is still a
1-cell spacer). A segment wider than the line emergency-breaks at
grapheme boundaries (`Width` mode only — min-content stays
widest-word); a single too-wide cluster (CJK at width 1) is placed
overflowing, never split. Don't reach for `textwrap` here: it returns
strings and can't map wrapped output back to styled runs.

`ElementKind::Paragraph` is the *only* inline formatting context: its
direct `Span` children are runs of one text (non-span children are
skipped); a bare `Span` leaf is a single-run paragraph through the same
engine (so it wraps and honors `\n` too — `Display::Inline` no longer
means "never wrap"). In `compute_child_layout` the paragraph branch first
runs `taffy::compute_hidden_layout` over the children (zeroed bounds, no
stale layouts on re-parent), then `compute_leaf_layout` over the
collected runs — so `Document::computed(span_under_paragraph)` is
zero, like `Display::None`. `text_align` lives in `Style`’s inheritable
inline group (builders `text_align`/`text_left`/`text_center`/
`text_right`); alignment is applied at paint, per line, via
`align_offset`. Element text draws clipped to the *content* box (it used
to draw under the border-box clip).

Hard-won taffy gotcha: `LayoutBlockContainer::compute_block_child_layout`
must route back through the display dispatch (`dispatch_layout`, shared
with `compute_child_layout`, threading `block_ctx` into only the block
arm — exactly what taffy's own `TaffyView` does). An earlier revision
called `taffy::compute_block_layout` directly, which silently forced the
block algorithm onto *every* child of a block container — flex
containers, paragraphs, leaves — bypassing the cache, the hidden pass,
and any display-based dispatch. Symptom: a child element "mysteriously"
laid out as if its display were Block (caught because paragraph children
kept getting real boxes despite the paragraph branch never running).

## `kosmos::presenter` (`Presenter`, `Encoder`, `Commands`, `Scroll`, `Screen`)

Frame pipeline: `DirtySpans` (cell-level diff) → `Coalesce` (merge small
gaps) → `Commands` (buffer diff → semantic `Command`s: `MoveTo`, `Style`,
`Grapheme`, `Scroll`) → `Encoder` (`Command` → cheapest real escape
sequence, using `CostModel` to pick between e.g. CUP vs CUF/CUB/BS).

`Presenter::present(prev, next, arena)` is the whole contract in one call:
brackets the frame in synchronized-output, detects+encodes a scroll (which
also mutates `prev` via `Scroll::apply` so the ordinary cell diff
produces the exposed-row residue for free), encodes the coalesced diff, and
**flushes**. It does not swap — the caller (`Runtime`) owns front/back and
swaps after `present` returns. `prev` is genuinely the caller's screen
model; `next` is read-only.

`Command::Scroll(Scroll)` wraps `Scroll` (`scroll_detection.rs`) rather
than duplicating its fields — `ScrollDetection::detect` produces a `Scroll`
as a plain fact (top/bottom/by) before it becomes a wire command, since the
presenter also needs it as a model operation (`Scroll::apply`, which
delegates to `Buffer::scroll_region`; `Buffer` also has whole-buffer
`scroll_up(n)`/`scroll_down(n)` built on the same helper).

**`Screen`** (`encoder.rs`) is the one mode switch the pipeline consults:
`Alternate` (alt screen — absolute addressing, every row exists),
`Primary` (absolute addressing, but rows below `scroll_height` must be
created by `\n`), `Inline` (relative-only — no CUP/VPA/HPA at all).
`EncoderOptions { screen, onlcr, capabilities }` replaced the old
`relative_cursor`/`alt_screen` bool pair; gates read as
`screen.is_alternate()` (insert-above queue, `\n`-forcing arm),
`screen.is_inline()` (origin park, first-move CR), `screen.is_absolute()`
(scroll detection, CUP recovery). `Program` maps `SessionOptions.
alternate_screen` → `Screen::Alternate`/`Screen::Inline`; `Screen::Primary`
is the default (both old flags false).

`Encoder` is the terminal-state model: `pen: Pen` (`Option<Point>` +
current `Style`), plus `width`/`height` it needs for two things — `\n` must
never be chosen when it could run past the last row, and printing through
the last column parks the pen in the delayed-wrap (phantom) state, kept
*in the coordinate* (`x == width`, no separate flag): the row stays exact
and the next `Move` writes the one movement every terminal agrees on
there, `\r`, then plans relatively (the reference's `atPhantom` reset —
formerly we forgot the cursor and ate a CUP per full-width row). It is
*not* dumb about screen geometry; screen geometry is terminal state, same
category as cursor position and SGR. `resize()` forgets the cursor — a
resize can reflow/move content in terminal-specific ways the tracked
position can't be trusted through. An *unknown* pen resolves via CUP,
except under `Screen::Inline`, where there is no absolute addressing:
the first move CRs to column 0 and *defines* the current row as the
region origin (screen.go `moveCursor`'s first-move branch). That branch
is why inline terminal resizes go through `Encoder::resize_inline` (via
`Presenter::resize_inline`), **not** `resize`: with no CUP to recover
with, the pen is the only anchor tying logical row 0 to a screen row —
forgetting it made the next repaint re-define the origin at the cursor's
row (the region *bottom*), shifting the region down one row and leaving
a stale copy behind on *every* resize event (the "stacked headers" bug,
caught on a PTY width-drag). `resize_inline` keeps the pen *row* and
resets `scroll_height`, matching the reference's `Screen.Resize` (which
keeps `s.cur`) — but deliberately parks the pen *column* at `x == width`
(the delayed-wrap state): the column is untrustworthy after a resize
(clamped, or dragged along by a reflowing terminal), and the phantom
state makes the next `Move` open with CR, the one column recovery every
terminal agrees on. Trusting the stale column instead painted frames at
a horizontal offset (side-by-side duplicate rows). It also sets the
presenter's `pending_clear`: the next `present` opens with
Move-to-origin + ED and blanks `prev` — the reference's `clearUpdate` /
`clearBelow(blank, 0)` — because after a width change the screen under
the region is rewrapped junk the span diff would never touch (it skips
blank→blank cells), which smeared stale fragments through every
repainted frame. The piece that makes the *row* anchor survive terminal
reflow: every inline `present` ends by **parking the pen at the region
origin** (row 0, col 0) — the one position a rewrap can never move
relative to the content, since wrapping a line only grows continuation
rows *below* its start. A pen left where the last dirty span ended (say
the body row) gets dragged down by the header's wrapped tail on every
shrink step, so the CUU re-anchor lands on the tail and abandons the
header's first fragment above — one junk fragment per resize event,
later merged horizontally by further reflows (the user-reported smear).
Parked at the origin, resize repaints are exact on reflowing *and*
non-reflowing terminals — verified against a Python reflow-terminal
model (xterm.js-style rewrap + cursor glued to its text offset) driving
the inline example through a full width drag. Gotcha found the same
session: `escape!`-style debug writes to `io::stdout()` in an app are
line-buffered — escape sequences carry no `\n`, so they all flush at
process exit as one blob (an absolute `Home` in there stomps the
scrollback, after teardown).

`Command::Move` runs through `move_to`/`relative_move`, translated from
charm cellbuf's `moveCursor`/`relativeCursorMove`
(`~/Developer/@ref/x/cellbuf/screen.go`). CUP is the baseline — taken
outright for long hops (`not_local`, the reference's taxicab heuristic) —
otherwise three whole plans are costed and the cheapest wins: relative from
the current position, `\r` + relative from column 0, `Home` + relative from
the origin. A plan is one `Step` per axis (VPA/HPA/CUD/CUU/CUF/CUB, `\n`×n,
BS×n, RI), a value implementing `CostModel` + `Escape` — the Go builds
candidate *strings* and compares lengths; we compare exact byte costs before
anything hits the wire. Ties keep the earlier candidate (absolute beats
relative — self-healing if the position model drifts). RI is guarded off row
0 (top-margin RI scrolls); `\n` is only chosen within the screen, and
without the alt screen is *forced* whenever the target row is beyond
`scroll_height` (rows that don't exist yet must be created by LF —
`scroll_height` inits/resets to 0, the reference's semantics; under
`Screen::Alternate` the forcing arm is gated off entirely, so the init
value is moot there). Under ONLCR (`EncoderOptions.onlcr`) a chosen `\n` also
resets the planned column to 0, so the x-axis step re-reaches the target.
Deliberately not translated: hard tabs (needs a TabStops model +
capability gating) and the reference's `overwrite` mode (print-through is
upstream Coalesce's call — two cost models would fight). `EncoderOptions
{screen, onlcr, capabilities}` is pub; `Program` sets `screen` from
`SessionOptions` and leaves `onlcr` false (raw mode disables ONLCR). While
wiring this up: `relative_cursor_cost` in `ansi` counted digits of `n + 1`
(CUU/CUD/CUF/CUB write `n` verbatim) — costs were off by one byte at every
digit boundary (9, 99, …), caught by the crate's own `assert_cost!` tests,
which now pass.

The end-to-end safety net is the **SimTerm oracle** (`presenter/sim.rs`,
test-only): a simulated terminal that interprets exactly the sequences the
pipeline can emit (CUP/CUF/CUB/CUU/CUD/VPA/HPA/Home/BS/CR/LF/RI/DECSTBM/
SU/SD/SGR/sync), fed thousands of random/mutated/scrolled frames across
three screen geometries, asserting grid == frame cell-for-cell after every
`present()`. It models BCE (scrolls fill with current-bg blanks) and is
deliberately *strict* where the encoder makes promises instead of relying
on terminal clamping: out-of-bounds targets and relative moves in the
delayed-wrap (phantom) state panic, so pen drift is caught at the guilty
move, not as a downstream grid mismatch. Its first run caught a real
cross-frame bug: `Commands`' per-stream style dedup started at
`Style::default()`, so a frame whose first dirty cells were unstyled never
emitted `Style(None)` while the encoder's pen still carried last frame's
SGR — `RangedCursor::style` is now `Option<Style>` (starts *unknown*; the
first style of every stream is emitted and the encoder elides it, same
division of labor as `Move`). Parse-back caveat baked into its alphabet:
the crate sets UnderlineCurly with SGR "23", which is also reset-Italic —
the oracle reads it as the standard reset and simply never generates the
ambiguous attributes (UnderlineCurly/UnderlineDouble/RapidBlink/Encircle).

Gotchas worth knowing before touching this again:

- **`ansi::CursorPosition(a, b)` is row-major**: it emits `ESC[a+1;b+1H`, so
  every call site needs `CursorPosition(y, x)`, not `(x, y)`. Easy to get
  backwards since `Point { x, y }` and most other APIs here are x-first;
  only ever caught by tests that move to a non-origin cell.
- **`ColorAttribute` is an SGR *parameter*, not a standalone escape** — don't
  `write_escape(ColorAttribute::Background(Color::None))` directly to reset
  background before a scroll (BCE invariant); go through
  `SelectGraphicRendition::Diff(from, to)` like every other style change, or
  you emit a bare `"49"` with no `ESC[...m` wrapper.
- The presenter's arena is threaded in from the caller (`Runtime` owns one
  `Graphemes` and passes `&arena` down through `Commands`/`Encoder`) —
  never construct a throwaway `Graphemes::new()` mid-pipeline, or any
  cluster too large for `Grapheme`'s inline storage silently resolves to
  `""`.

#### Presenter roadmap (screen.go translations still open)

Ordered; the SimTerm oracle (done) is the safety net for all of them.
Done so far: **EL-right, ECH, REP, ED-below, capabilities + env wiring,
ICH/DCH + EL-left, inline groundwork (phantom/scroll_height/ONLCR/
InsertAbove), inline mode proper** (`Runtime::inline` + `Program::inline`
— see the runtime/program sections; the presenter details below).

1. **Live capability negotiation** (DA1 & friends) — the forcing function
   for the open `TerminalSession` capability decision and the
   `@RESTORE`'d decoder replies; the static `$TERM` tier is wired.
2. **Hard tabs** (TabStops + literal `\t`s forward / CBT back) — extra
   `Step` candidates in `relative_move`; CBT gated on `Capabilities::CBT`.

**Capabilities**: `ansi::Capabilities` (bitflags: VPA/HPA/CHT/CBT/REP/ECH/
ICH/SD/SU/DCH) + `from_term($TERM)`, the reference's `xtermCaps` table
(alacritty lacks CHT, GNU screen lacks REP, linux console keeps only
VPA/HPA/ECH/ICH/DCH, unknown terminals get none). `EncoderOptions.caps`
defaults to `All`; `Presenter::with_options` → `Runtime::with_options` →
`Program::new` wires the real thing: `caps` from `$TERM`, `screen`
from `SessionOptions.alternate_screen`. The encoder gates VPA/HPA in
`relative_move` and REP/ECH below; CUP/CUU/CUD/CUF/CUB/EL/ED/RI/SGR are
core and never gated. The oracle runs profiles `All`, `None`, and `linux`
to cover the fallbacks; PTY-smoke-tested that `TERM=dumb` keeps gated
sequences off the wire end-to-end.

**`Command::EraseBelow`** (ED, from `clearBottom`): a pre-pass in
`Presenter::present` right after scroll detection. `clear_bottom(prev,
next)` finds the all-`Cell::EMPTY` bottom region of `next` (default style
only — the strictest blank) and returns its first row that still differs
in `prev`, requiring **two+ differing rows** (below that, the per-row EL
the ordinary diff emits costs the same). The presenter emits `Move{0,top}`
+ `EraseBelow` (`ESC[J`, cursor stays; same BCE bg-reset as Scroll via
`Encoder::reset_background`) and blanks `prev`'s rows like
`ScrollCommand::transform` does, so the span diff skips the region.

**`Command::Erase { n, to_eol }`** (EL-right + ECH, from `clearToEnd`/
`emitRange`): `Commands` computes `erase_from` per span — a blank
qualifies only with no attributes and no foreground (attributes paint on
blanks; the screen model compares cells exactly); background is free
(EL/ECH fill with the pen bg, which the run's preceding `Style` set).
`to_eol` additionally requires everything beyond the span to end-of-row
in `next` to be that same blank. **Erase always ends its span** — EL/ECH
leave the cursor in place and mid-span positioning relies on
print-through, so interior blank runs go through `Repeat` (spaces print).
Encoder choice: EL when `to_eol && n ≥ 3` (also rewrites the clean tail —
self-healing), else ECH when gated-in and strictly cheaper than `n`
spaces, else spaces (which keep the delayed-wrap insurance).

**ICH/DCH + EL-left** (`transformLine`/`insertCells`/`deleteCells`): a
per-row pre-pass in `present` after `clear_bottom`, same prev-rewrite
pattern. Because `prev` is rewritten *before* the encoder runs, the
resulting commands (`EraseToStart`, `InsertBlanks{n}`, `DeleteCells{n}`)
are **imperative** — no encoder fallback — so ICH/DCH are gated on
`Encoder::caps()` in the *presenter*; EL 1 is core, never gated. All
three arms BCE-reset the background and leave the cursor put. Blanks are
strict `Cell::EMPTY` throughout (stricter than the reference's styled
`blank`). `clear_leading`: fires when `next`'s leading blank run outgrows
`prev`'s by more than EL 1's 4 bytes (prev's own leading blanks erase
free) — emits `Move{n_first−1}` + `EraseToStart`, blanks `prev[..n_first]`;
whole-blank rows stay with the ordinary diff (EL-right from col 0 is
cheaper). `detect_shift`: anchors at each row's *last non-blank* — if
equal cells at different columns, walk the matching suffix back to the
last really-differing pair; the shift sits just right of the walk
(`at = min+1`, `k = |Δ|`), and beyond the anchors both tails are blank so
the match extends to the margin by construction. Cursor/cut cells nudge
right off wide-pair seams (sound: walked pairs are equal); an insert
whose push-off boundary `prev[width−k]` splits a pair bails outright.
Cost gates follow the reference: insert = ICH bytes + k repainted cells
vs. printing through the pre-walk anchors (Go's opaque
`nLastCell < nLastNonBlank` putRange condition deliberately dropped);
delete = DCH bytes vs. EL + printing through `next`'s anchor — both kept
in *additive* form because nudging can push `at` past an anchor
(subtraction underflows). The prev rewrite is one rotate + fill per row
(insert: `rotate_right(k)` + blank the opened gap — the span diff then
paints the gap, which realizes the reference's insertCells-prints-inline;
delete: `rotate_left(k)` + blank the tail, matching DCH's BCE fill). The
SimTerm models `@`/`P` strictly (bounds + pair-split asserts); generator
frame kinds 5 (mid-row insert/delete shifts) and 6 (leading-blank growth)
exercise the pass across all capability profiles.

**Inline groundwork** (phantom, scroll_height, ONLCR, InsertAbove): the
delayed-wrap state lives in the pen coordinate (`x == width`; `Move` CRs
out of it — see the `Encoder` paragraph above), which keeps the pen known
through full-width rows *and* is what makes `Screen::Inline` viable (a
CUP fallback doesn't exist there; an unknown pen instead CRs and defines
the current row as the region origin). `scroll_height` inits/resets to 0;
the `\n`-forcing arm only runs off the alt screen, and with absolute
moves available 8+ newlines tie CUP and lose the tie — the forcing only
*matters* under `Screen::Inline`, which is fine (that's inline's
configuration; the encoder unit tests pin it). Scroll detection is gated
on `screen.is_absolute()` in `Presenter::present` — DECSTBM regions are
absolute rows. `InsertAbove` (scrollback history above an inline session):
`Presenter::insert_above(text)` queues `\n`-split lines truncated to the
width (grapheme-cell measure; escapes *not* skipped yet — styled history
truncates early), no-op under `Screen::Alternate`; the flush
(`Encoder::insert_above`, start of the next `present`) is the reference's
`queueAbove` dance — `Move(0, height-1)`, `\n`×k (screen scrolls up, top
rows leave into history), CUU(height−1+k) to where the content top landed,
IL k (content pushed back in place), lines each sealed `\r\n`
(ONLCR-proof), full SGR reset (line content is caller bytes — the SGR
model can't survive it). The `\r\n`s end on the content's top row, so the
pen ends *known* at the origin and `prev` stays valid: history costs no
repaint. Untestable in the SimTerm (the dance's CUU deliberately climbs
*above* the screen into rows the grid doesn't model — a real terminal's
display is taller than an inline region); pinned byte tests cover it, and
`random_frames_relative_inline` oracles the rest of the inline config.

**`Command::Repeat { grapheme, width, n }`** (REP, from `emitRange`): any
run of ≥ 2 identical cells (wide heads never run — their continuation
breaks equality). Encoder emits print + `ESC[n-1 b` only when: REP is in
caps, the grapheme is one non-control ASCII byte (REP repeats the last
*character* — clusters break), the run stays strictly left of the wrap
column (REP × delayed-wrap is terminal-specific), and it's strictly
cheaper; otherwise it prints the run plain. The SimTerm models REP
strictly: anything but a print immediately before invalidates it.

#### Layout: `Space` / `Available` (`layout/layout_values.rs`)

`Available` is a 1:1 mirror of `taffy::AvailableSpace`: `Pixel(u32)`
(definite), `Min` (min-content), `Max` (max-content). `Space` is
`Size<Available>` — the width/height *constraint* handed into a layout
pass. Keep this distinct from `Length` (`Value`/`Percent`/`Auto`), which is
a *style property* on an element (`size`, `width`, `height`, `min_size`,
`max_size`). `Runtime`/`Document::compute_layout` only ever deals in
`Space`; elements only ever deal in `Length`.

## `utils`

### `utils::nested`

Jagged collections stored flat: one `values` buffer + a `starts` index
array. Invariant everywhere: non-empty ⇔ `starts` has *groups + 1* entries
and `starts.last() == values.len()` (`from_raw` debug-asserts it); group
`i` is `values[starts[i]..starts[i+1]]`.

Trait tiers, split by what the storage can actually do:

- `Nested` (read) — implementors provide only `values()` + `starts()`;
  everything else is a default. **Two indexing levels, named apart**:
  standard slice names are element-level over the flat buffer
  (`get`/`get_or`/`iter`/`len`/`is_empty`/`first`/`last`, and
  `Index<SliceIndex>` on the concrete types); group access is spelled out
  (`group(i)`/`group_or`/`groups()`/`count()`). `borrow()` hands out a
  `NestedSlice`.
- `NestedMut: Nested` (in-place mutation) — `values_mut`/`borrow_mut` +
  `get_mut`/`iter_mut` (flat) and `group_mut`/`groups_mut`. **No growth
  here**: this is the tier `NestedSliceMut` (a `&mut` borrowed view over
  fixed-length slices) can honestly implement — an earlier revision merged
  growth in, which forced the view to answer `try_push` with a fake
  `Overflow`, panic in `truncate`, and "clear" by detaching its borrow.
- `NestedGrow: NestedMut` — one growth trait with `type Error`
  (`Infallible` for `NestedVec`, `NestedError` for the fixed-capacity
  `NestedArray`, so array overflow is a visible `Err`, not a panic):
  `try_push` (new single-element group), `try_push_group`, `try_extend`
  (append one value to the last group), `try_extend_group`, plus
  `truncate`/`pop` (element-level), `clear`, `capacity`, `try_from_groups`.
- `NestedInfallibleMut: NestedGrow<Error = Infallible>` — blanket impl
  giving `push`/`push_group`/`extend`/`extend_group`/`from_groups` that
  unwrap by matching the uninhabited error (zero cost); this is how
  `NestedVec` keeps a plain `push`.
- `NestedFrom<'a, T>: Nested` — `from_raw_parts(&'a [T], &'a [usize])` +
  `from_nested`; implemented by `NestedSlice` (borrowing) *and* `NestedVec`
  (copying). `NestedSliceMut` can't implement it (shared refs can't make a
  mut view) and keeps its inherent `from_raw`.

Gotchas / decisions:

- `NestedVec<T, N, M>`: `N` = inline capacity of `values`, `M` = inline
  capacity of `starts` (`starts` accidentally used `N` before).
- Subviews can carry offset starts, so `PartialEq` on
  `NestedSlice`/`NestedSliceMut` compares *group-wise* (not raw
  representation), and `NestedVec::from_nested` normalizes (rebases starts
  to 0, drops the buffer prefix).
- `NestedIndex` is one trait with `get` + `get_mut` (the old
  unchecked/raw-pointer/`index` methods are gone). `usize` → `&[T]` group;
  `(group, element)` → `&T`: `nv.group((1, 0))` / `nv.group_mut((1, 0))`.
- `truncate(len)`/`pop()` are element-level: boundaries past the cut drop,
  the group containing the cut shortens; `truncate(0)` restores the
  canonical empty state (`starts` empty, not `[0]`).
- `NestedSlice::into_values()`/`into_starts()` return the parts with the
  view's full `'a` (the trait accessors reborrow from `&self`) — what
  `Params::group` needs to hand out `'a`-lived slices.
- Everything is parameterized over the offset type: `Nested<T, O: Offset =
  usize>`, `NestedVec<T, N, M, O>`, etc. `Offset` (u8/u16/u32/usize) is
  `from_usize`/`to_usize`; `from_usize` debug-asserts on overflow (growing
  past the offset domain is a capacity-bounds bug, not a runtime
  condition). The default keeps every existing call site source-identical;
  narrow `O` where the value count is statically bounded.
- All four types impl `Display` (requires `T: Debug`), printing the same
  `[[1, 2], [3]]` shape as `Debug`.
- `nested![1, 2, 3]` = three single-element groups (`from_values`);
  `nested![[1, 2], [3]]` = two groups. The macro is `$crate::`-hygienic.
- `soa_nested_vec.rs` (a lengths-not-starts experiment) was dropped.

### `utils::ranged_bitmap`

Bitmaps with word-at-a-time range ops, in four storage flavours:
`BitmapArray<N>` (inline `[usize; N]`), `BitmapVec` (boxed slice),
`SmallBitmapVec<N>` (`N` blocks inline then heap), `Bits`/`BitsMut`
(borrowed `[usize]` views, `repr(transparent)`). `base.rs` holds the free
functions they're all built from.

**The naming straightening (the whole point of the rewrite)**: there are
*three* quantities and the old code had two names for them, meaning
different things per type — `BitmapVec::capacity()` returned the logical
bit count while `SmallBitmapVec::capacity()` returned the physical one, and
`len()` returned *blocks* on both. Now, everywhere:

- **`len()`** — **bits** the bitmap logically holds
- **`capacity()`** — **bits** addressable without reallocating, *always*
  derived as `blocks() * BITS_IN_USIZE`, never stored
- **`blocks()`** — `usize` **words** allocated

**The invariant that makes it all cheap: every bit at or past `len` is
zero.** New blocks are allocated zeroed and only `truncate`/`pop` clear a
tail, so it's nearly free to maintain — and it's what lets `count_ones`,
`iter`, `ranges` and `first_set` read the raw blocks with no bounds
plumbing. `count_zeros()` is then exactly `len - count_ones()` (the old
version counted *physical* zeros and compared them against a *logical*
capacity — that mismatch was one of the two failing tests). The fixed
flavours (`BitmapArray`, `Bits`/`BitsMut`) satisfy it trivially: their
`len` *is* their capacity, so every bit they name exists from birth.

**`BitRange` replaces every `_range` variant** (`range.rs`). The obvious
shape — `trait BitIndex<T>` implemented *for each bitmap* — needs one impl
per (bitmap, index) pair: 4 containers × 7 index shapes = **28 impls** of
real logic that can drift. Instead the index type's only job is
`resolve(self, len) -> Range<usize>`, so it never touches a bitmap: **7
one-line impls**, and the operations stay inherent methods generated once.
So `set`/`set_range` collapse to `set`, `unset`/`unset_range` to `unset`,
`is_range_set`/`is_range_unset` to `is_set`/`is_unset`, and `fill()`/
`clear()` are gone in favour of `set(..)`/`unset(..)` — which also kills
the old `clear` ambiguity. `bitmap.set(5)`, `set(10..20)`, `set(30..=39)`,
`set(..3)`, `unset(..)` all work.

The bit that makes growth well defined: **only the open-ended forms (`a..`,
`..`) consult `len`**, and those are bounded by it by construction, so a
range that can extend past the end never needed the length to resolve.
`a..b`, `..b`, `..=b` and a bare `usize` resolve independently and grow.
`(50..).resolve(10)` is empty (`50..50`), never backwards; the inclusive
forms saturate rather than overflow at `usize::MAX`; an explicit backwards
range trips a debug assert and is empty in release.

Methods live once in `bitmap_macros.rs` (named that, not `macros`, because
`utils::nested` already exports a `macros` module and lib.rs globs both —
the collision is an `ambiguous_glob_reexports` warning). Arms split by what
a storage can honestly do: `bitmap_read!` (immutable, incl. the set
predicates), `bitmap_write!` (`unset`, never changes `len`),
`bitmap_fixed!` (`set`/`try_set` that *panic* out of range — nowhere to
grow), `bitmap_grow!` (`set` that extends `len`, plus `reserve`/`resize`/
`truncate`/`push`/`pop`/`next_free`), `bitmap_ops!` + `bitmap_operators!`
(set ops and their operators). Each type supplies only its blocks field and
a one-line `len()`; growable ones also supply `reserve_blocks()`.
`bitmap_fixed!`/`bitmap_grow!` provide the `grow_to_fit`/`clamp_len` hooks
`bitmap_ops!` builds on (no-ops for the fixed flavours, hence the
`#[allow(dead_code)]` — the borrowed views take `bitmap_fixed!` without
`bitmap_ops!`). Doc *examples* deliberately live on the types, not in the
macros, so they aren't duplicated 4× into the doctest run.

Macro gotcha: `bitmap_operators!` takes the operator trait as an **ident**
with `core::ops::` spelled out inside the macro, because a `$x:path`
fragment cannot be followed by `<` — `$trait<&'b $ty>` fails to parse.

Canonical vocabulary (was: `clear(bit)` meaning unset-one-bit on
`BitmapArray` but `clear()` meaning empty-everything on `BitmapVec`;
`check_range_is_set` vs `is_range_set`; `first_set_bit_from_offset` vs
`first_set`; `iter_in` vs `iter_range`): `set`/`unset`/`get`,
`is_set`/`is_unset`, `first_set`/`first_unset`/`next_free`,
`count_ones`/`count_zeros`, `iter`/`iter_range`/`iter_ones`/`iter_zeros`/
`ranges`, `union`/`intersection`/`difference`/`symmetric_difference` (+
`_with` and operators), `is_disjoint`/`is_subset`/`is_superset`,
`len`/`is_empty`/`capacity`/`blocks`. In `base`: `clear_range` →
`unset_range`, `count_zeroes` → `count_zeros`.

**`first_unset` is a pure bounded search returning `None`**, symmetric with
`first_set` — `first_unset(10..20)` looks only in that window. The
allocator idiom lives in **`next_free()`** instead: `usize` on the growable
types (the first clear bit, else the first bit past the end, which setting
grows into — always succeeds) and `Option<usize>` on the fixed ones (`None`
when full — nowhere to grow). An earlier revision folded the grow-into
answer into `first_unset` itself, which stopped working once ranges landed:
`10..` resolves to exactly `10..len`, so it can't be told apart from an
explicit `10..len`. Both `base` fns take a `len` bound and clamp to
capacity, so an empty slice or out-of-range `start` yields `None` rather
than the old index panic at exactly `start == capacity`.

**Set operation lengths are per-op, not uniform** — each result is the
tightest length that can hold a set bit, so nothing gains guaranteed-zero
padding (which would inflate `len`/`count_zeros` and break `==`): union and
symmetric difference take `max`, intersection `min`, difference the left
side's. The container invariant makes this correct *without masking*: past
the shorter operand's length every bit is already zero, so `&` and `-`
cannot produce a set bit out there. `intersect_with` therefore iterates all
of `self`'s blocks against `other.get(i).unwrap_or(0)`, which both
intersects and clears the discarded tail in one pass. Deliberately not
`Option<Self>`: `None` and `Some(<empty>)` would both mean "nothing in
common", a distinction carrying no information.

`iter_ones()`/`iter_zeros()` yield **positions**, skipping a word at a time
via `trailing_zeros` — the reason to prefer a bitmap over `Vec<bool>` on
sparse data, and the companion to the run-oriented `ranges()`.
`FromIterator<bool>`, `Extend<bool>` and `IntoIterator` (owned and `&`) are
implemented; `BitmapArray`'s `FromIterator` truncates past its capacity
rather than panicking, since there is nowhere to put the overflow.

Gotchas that bit us, worth not re-introducing:

- **`Iter`/`Ranges` count bits, never blocks.** Both used to be built two
  ways with contradictory units (`Iter::new` set `end = blocks.len()`,
  `iter()` set `end = capacity`), and `ranges()` passed `blocks.len()` as a
  *bit* end — so a 4-word bitmap only ever scanned bits 0..4. Constructors
  now take explicit bit bounds. `Iter` yields `false` past the physical
  end, which is what makes `iter_range` past the end well defined.
- `Iter` implemented `ExactSizeIterator` while leaving `size_hint` at
  `(0, None)` — a contract violation that also killed `collect`
  preallocation. It now has a tight `size_hint` (plus `DoubleEndedIterator`).
- **The `try_*` range fns had inverted guards** — `try_set_range` returned
  `Err` exactly when in bounds and proceeded into unchecked writes when
  out of them. `try_set`/`try_unset` were off-by-one / compared a *block*
  index against a *bit* count. All now `>=`-check bits, and `BitError` is
  one `OutOfBounds` variant rather than `Overflow`/`NotFound` picked at random.
- `update_range`/`check_range` indexed `blocks[block]` even for `len == 0`,
  so `set_range(&mut [], 0, 0)` panicked; both early-return now.
- `slice[start..]` where `start` is a *bit* index was the shared bug in
  `BitmapVec::iter_in` and `BitmapArray::iter_in` (the latter also
  underflowed on `len - start`). It's the mistake the bit/block naming
  above exists to prevent.

Tests: `tests.rs` runs one macro-generated suite (`shared_suite!` /
`growable_suite!` / `fixed_suite!`) across every flavour, so behaviour
can't drift per type. The safety net is **`oracle!`** — drives a container
and a naive `Vec<bool>` model through ~9k random ops each (set/unset/
truncate/resize/push/pop/`set(..)`/`unset(..)`/reserve) and compares
*every* observable after each one: sizing, counts, `iter`/`ranges`/
`iter_ones`/`iter_zeros`/`next_free`, the iterator traits, bounded
`is_set`/`is_unset`/`first_set`/`first_unset`/`iter_range` at probes
deliberately past the end, and all four set ops (plus operators and
predicates) against a second, independently-sized bitmap — which is what
actually pins the per-op length rules. `count_ones` reading raw blocks is
what makes it a real check that no stale bit survives a `truncate` or an
intersection.

## `ansi::models::parameters`

One `Param`-based implementation for the whole crate (the lossy `u16` twin
and the decoder-local third copy are gone). `Param(Option<NonZeroU16>)` is
offset-encoded (`n + 1`), so "present but omitted" (`CSI ;5m`), explicit
`0`, and out-of-range stay distinguishable — ANSI defaults are
per-sequence (0 for ED, 1 for CUU, -1 for mode reports). Domain is
`0..=Param::MAX` (= `u16::MAX - 1`); `Param::Some` clamps. `Display` of an
omitted param is *empty* (it's the wire format — escape output
round-trips); `Debug` prints `Param::None`.

The API is written once, in `traits.rs`, and implementors only supply
`inner()`/`inner_mut()` (so the three storages can't drift):

- `Parameterized` (read; `type Inner: Nested<Param>`): **standard tier**
  deals in values — flat `get`/`get_or(→u16)`/`iter`/`iter_or(default)`
  (the explicit-copy path; there is deliberately no zero-cost `&[u16]`
  view, the offset encoding forbids reinterpretation), `len`; group-level
  `main(i)`/`main_or` (main parameter i's value — what nearly every
  decoder site wants), `sub(i, j)`/`sub_or` (`j` indexes the whole group:
  `sub(i, 0) == main(i)`), `has_subs`, `group`/`groups`/`groups_or`
  (value iterators), `count`. **Param tier** deals in storage refs:
  `param(i)` (flat `&Param`), `param_group(i)` (`&[Param]`),
  `param_groups()`. Plus `as_params()`/`to_parameters()` — deliberately
  *not* named `borrow`/`to_owned`, which collide with the blanket
  `std::borrow::Borrow`/prelude `ToOwned`.
- `ParameterizedMut: Parameterized where Inner: NestedGrow<Param>` —
  `try_push` (new main param), `try_extend` (subparam onto the last),
  `_group` variants, `truncate`/`pop`/`clear`/`capacity`,
  `param_mut`/`param_group_mut`/`param_groups_mut`.

Storage types: `Params<'a>(NestedSlice)` the borrowed view (`Copy`),
`Parameters<N = 2>(NestedVec)` owned/growable with infallible inherent
`push`/`push_group`/`extend` sugar (used by `CsiSequence`/`DcsSequence`
builders and the `params!` macro), `ParametersArray<N = MAX_PARAMETERS>`
(= 32, ECMA-48's cap) stack-allocated for the decoder's hot path. All
three run on **u16 offsets** (values cap at 65535, so u16 suffices
exactly); it must be *one* offset type across the trio because `Params` is
a single view type over both storages. This shrank `ParametersArray` from
336 to 132 bytes (pinned by `tests/param_sizes.rs`).
`ParametersAccumulator` wraps `ParametersArray` and now preserves omission
(`flush` pushes `Param::from(value.take())`, not `unwrap_or(0)`); its
`has_any()` distinguishes `CSI m` from `CSI 0 m`. `from_str.rs` holds the
one `FromStr` parser behind both owned types (generic over
`NestedGrow<Param>`), parsing empty fields as omitted — `"1;;2"` →
`Some(1), None, Some(2)` — so parse ∘ display is the identity.
`CsiSequence::from_str`/the vte-compat parser tests now expect omission
(`CSI ;4m` is `[None, Some(4)]`, **not** `[0, 4]`).
