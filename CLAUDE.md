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

### `ops` (`TerminalSession`, `SessionOptions`)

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

## `program` (`Program<Context>`, `Tick`, `Draw`)

The composition layer above `kosmos::Runtime`: `App` owns `TerminalSession`
(session) + `Listener` (events) + `ProgramRuntime<Context>`
(= `Runtime<Context, BufWriter<File>>`). Field order **is** drop order:
runtime (flushes its writer) before terminal (leaves the alt screen), or a
buffered frame splatters onto the primary screen. `App` also has an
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
(`dispatch` merges an implicit `Tick::Draw`). The `Draw` trait exists only
because each mode's `render()` is an inherent method on a concrete
`Runtime` impl — a program-local trait keeps `App` generic over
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

### `kosmos::next` — the display-list pipeline (`RenderSource`, `RenderCommand`, `RenderCommand`)

The `next/` rewrite of the frame pipeline. It runs:

```
Draw::measure(space) -> Size          // also the layout pass; mutates
Draw::paint(viewport) -> impl Iterator<Item = DrawCommand>
        │  rasterize()
   back: Buffer
        │  Presenter::present(&mut front, &back) -> &[PresentCommand]
   Encoder::encode -> bytes
```

**Two command streams, deliberately.** `RenderCommand`
(`next/renderer/command.rs`) is the *display list*: `Style(Option<ansi::Style>)`,
`Put { at, grapheme, width }`, `Fill { rect, grapheme }`. It describes content,
feeds the rasterizer, and never reaches the wire. `RenderCommand`
(`next/renderer/presenter/command.rs`) is the wire stream the diff produces:
`Move`/`Style`/`Grapheme`/`Scroll`/IL/DL/ICH/DCH. One shared enum was tried
first and it forced `_ => {}` into `Encoder::encode`, which silently dropped
every variant only the draw side produces — the reason nothing painted. Both
matches are now exhaustive; keep them that way.

**The display list is post-transform and post-clip.** `translate`, `intersect`,
`save`, `restore` are recorder *state* and never appear as commands, so a list
is flat, absolute, replayable, and (when damage lands) its rects are the damage.

**No lifetimes anywhere in the pipeline**, and this is load-bearing rather than
cosmetic. `ElementKind::Span` holds a `Cow<'_, str>` that may be `Owned`, so a
command buffer living across frames provably *cannot* borrow document text.
Hence `DrawingContext::text(&mut self, position, text: &str)` — it borrows for
the call only, and the recorder segments into per-cluster `Put`s immediately.
The previous shape, `fn text(&'a mut self, .., &'a str)` against the *trait's*
lifetime, made the method callable exactly once per context; it is why
`Document::paint_runs` was commented out and why `Render<'a>`, `Presenter<'a>`,
`Renderer<'a, ..>` and `App<'a, ..>` all carried an unsatisfiable parameter.

**One content trait.** `RenderSource` absorbed `Draw`; `RenderCommands`,
`DocumentRenderer` and `CanvasRenderer` are gone. `paint` returns
`impl Iterator + '_` so laziness is a per-type choice: `Document` records into a
`Vec` field it `clear()`s rather than drops (zero steady-state allocation) and
could become a lazy `tree.traverse()` walk without touching the seam; `Canvas`
is push-shaped and always needs the buffer. `paint` is **infallible** — commands
are data. `Renderer::render` must call `measure` first: it *is* the layout pass,
so skipping it paints an unlaid-out tree, which is to say nothing.

**`Presenter::present` takes `front: &mut Buffer`** and applies each detected
scroll to it (`Scroll::apply` → `Buffer::scroll_region`) before diffing. `front`
is the model of the screen; if it does not move with the terminal, the cell diff
repaints every scrolled row and the scroll command is pure added cost. Spans are
**re-derived after** the apply — `Spans`/`Coalescing` are `Copy` and capture
`&Buffer`, so spans taken earlier describe a screen that no longer exists.

Gotchas paid for once:

- **`ansi::CursorPosition(a, b)` is `(x, y)`** here — it emits `ESC[b+1;a+1H`.
  (The old `rendering/` pipeline's is row-major; they are different types.)
- **A scroll must set DECSTBM.** Without the region, IL/DL act on every row below
  the cursor and `bottom` means nothing. It also BCE-resets the background, routes
  both margins through `Anchor` (an inline region's rows are not screen rows), and
  **forgets the pen** — DECSTBM homes the cursor on some terminals and not others,
  so a stale pen made the next `Move` wrongly elided.
- **`back.clear()` before rasterizing.** After the swap, `back` holds the frame
  from *two* frames ago; without the clear a shrinking element leaves its tail.
- `ChangeSet::Mode` and `ChangeSet::Size` invalidate as **siblings**. Nested, a
  mode switch at constant size never dropped the screen model.
- `BufferDrawingContext::new` computed the full-buffer clip and then built its
  state with `default()`, whose clip is `Rect::ZERO` — so it clipped every draw
  away and painted nothing. Caught by `recording_and_direct_painting_agree`,
  which runs `Document::paint_into` down both the buffer and the recorder path
  and requires the buffers to match cell-for-cell. That test is the standing
  guard against the two paths drifting, and it needs no text engine.

Out of the tree, deliberately: **text rendering** (`layout/measure/inline.rs`
deleted, `paint_runs` commented, paragraph measure hard-coded to `0.0`,
`layout/parley.rs` not wired into `layout/mod.rs`) — the in-house vs. parley
decision is open, and the tests that need text are `#[ignore]`d with that
reason. Inline `fit` is also out, being reworked separately.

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
`Runtime::finish` (inline only; `App` calls it unconditionally on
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

### `layout::layers` (`Layers`, `Layer`, `LayerId`)

Paint order decoupled from tree order. A **layer** owns no elements: elements
*join* one (`Document::assign(element, layer)`) and the join is **inherited by
the subtree** until a descendant joins another — so you tag the node that opens
an overlay, not every node inside it. `Layers::resolve` turns those sparse
assignments into a dense `tree::Partition<ElementId, LayerId>` in one O(n)
`traverse` (an explicit `stack` restores the ancestor's layer on `NodeEdge::End`);
everything downstream is O(1). It runs from `Document::prepare_paint`, i.e. once
per frame before paint.

Layers reorder **painting only** — geometry still comes from the ordinary
layout pass, so an overlay that must also leave the flow needs
`position: Absolute` (the `absolute()`/`top`/`right`/`bottom`/`left` builders
on `Styled`, added with this). `Layer` carries the policy the tree can't
imply: `z` (paint order, `Layers::order()` sorts stably so equal `z` keeps
creation order), `visible` (a paint-time switch, *not* `Display::None` — the
box still occupies its space), `focus: FocusMode`, and `bounds`.

`Document::paint` runs **one full tree walk per visible layer**, drawing only
the elements resolved into that layer but always descending (a child can be in
a layer its parent isn't). It is deliberately not a walk of the layer's flat
element list: translation, clipping and inherited style all accumulate down the
tree, so a flat list would need a precomputed copy of all three per element and
three more things to keep in sync. Documents that never created a layer take
the old single walk with no per-element lookup at all — which is also what
keeps a bare `paint()` correct when `measure` was never called (nothing
is resolved, so every lookup would miss and nothing would draw). A paragraph
paints entirely in its own layer: an inline formatting context is one thing to
lay out, so splitting its runs across strata has no meaning.

`Layer::bounds` is in **absolute** terminal coordinates (see the `Layout`
frames section below) and is filled by `resolve_layers`. It's what input
routing will hit-test against.

Two gotchas that cost real time:

- **`LayerId` is a slotmap key used as a dense group index**, which only works
  because `tree`'s `id!` macro now returns the *slot index* from
  `Into<usize>`. It used to return `as_ffi()` whole, which packs the version
  into the high 32 bits — so `Id::from(i).into() != i` and `Partition`/
  `Buckets` would `resize` to four billion on the first non-null key. Related:
  `LayerId::none()`'s slot index is `u32::MAX`, so **null is never a valid
  layer** — the base layer is `Layers::base()` = `LayerId::from(0usize)`, and
  the dead `Layout.layer` field (which defaulted to `none()`) is gone; the
  partition is the single source of truth.
- **`Style::DEFAULT.inset` is now `auto`, not zero** (the CSS default). With
  zero, the *opposite* edge of an absolutely-positioned box is pinned to its
  container, so `.absolute().top(3).left(36)` on an auto-sized element
  stretched it to the container's bottom-right corner instead of
  shrink-wrapping — which, on a span with a background, painted a huge
  rectangle over everything below and right of it. `Position::Static` is
  unaffected: taffy resolves an auto inset to zero for in-flow boxes.

`examples/document.rs` is the demo: three strata over one tree, where the modal
is the *first* child inserted and still paints *last*, and a `z: 20` badge cuts
through the `z: 10` modal's border. Tests live in `document.rs`.

### `Layout`'s two frames of reference (absolute vs. local)

taffy reports a node's location **relative to its parent**. That is the right
frame for the layout algorithms and the wrong one for everybody else — hit
testing, layer clips and input routing all answer "where *on screen* is this?".
So `Document::place` accumulates the origin down the tree once, at the end of
`measure()` (the moment geometry becomes valid, **not** lazily from paint), and
stores it as `Layout::origin`. `Document::resolve_layers` runs right after it,
unioning each layer's bounds out of those origins.

**Don't try to fold either into `LayoutContext::compute`.** That was attempted
and reverted: `compute` is re-entered recursively by taffy, so there is no
subtree *exit* at which to unwind an origin stack — its `origins` stack was
never pushed or popped, and the guard keyed off `NodePosition::Start`, which is
about sibling order rather than depth, so every node but a first child kept a
default origin. Layer bounds went the same way via a `measure_and` callback that
fires once, for the root, making a layer's bounds only ever the root's box.
Accumulation down a tree wants a traversal; that is what these two passes are.

**Absolute is the unqualified name.** `Layout::{origin, border_bounds,
content_bounds}` and — importantly — `impl Bounded<u16> for Layout` are all
absolute. `Bounded` is the trait generic geometry code reaches for, and
`Contains<Point>` is blanket-implemented over it, so `layout.contains(&point)`
is a correct hit-test with no caller-side accumulation. Against a
parent-relative box that method is silently wrong for every node but the root,
which is exactly the class of bug the flip exists to prevent.

The relative frame survives under names that say so: `local_origin`,
`local_border_bounds`, `local_content_bounds`. There is exactly **one**
consumer — `Document::paint`'s recursive walk, which nests `ctx.translate` so
each node is placed inside the frame its parent established. Both frames are
generated by one private `border_box(origin)` / `content_box(origin)` pair, so
they cannot drift into disagreeing about a size or an edge; the tests pin that
(`local_and_absolute_differ_only_by_the_origin`) alongside the accumulation
invariant (`absolute_origin_is_the_accumulated_local_origin`).

Gotcha: `content_box` is spelled with the rounded `u16` border/padding edges
rather than taffy's `content_box_x()`, so the content box starts on the same
cell the border and padding were actually drawn at.

Worth knowing before trusting it: **`Dirty` is write-only.** `Layout::dirty` is
maintained by every mutation and its sole reader, `is_dirty()`, has no call
sites; `Layer::dirty` likewise. Deliberately kicked rather than deleted —
rationale and the conditions for resolving it in `NEXT.md`.

### `buffer::index` (`BufferIndex` + `Ext`/`Sources`/`Iter`)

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

### `buffer::graphemes` (`Grapheme`, `Arena`, `Cluster`, `Source`, `Graphemes`)

**The pivotal fact: an inline `Grapheme` is one Unicode *scalar*, not "≤4 UTF-8
bytes."** The handle is one `u32` — bit 31 extended tag, bits 29..31 width
(`0..=2`), bits 26..29 [`GraphemeClass`], bits 0..26 payload. A `char` is at
most 21 bits so it fits with room to spare; four arbitrary UTF-8 bytes would
need all 32 and leave nowhere for the tags. So `"e\u{0301}"` (3 bytes, two
scalars) **interns**, and a `[u8; 4]` handle was rejected separately — a 3-byte
payload loses the astral plane, i.e. most emoji and half of Nerd Fonts.

An earlier revision had both models at once and it was wholesale broken:
`as_str` did `cast_ref::<u32, [u8;4]>` + `from_utf8_unchecked` over a *scalar*
payload (UB, and it read the tag bits as text), `try_from_str` called
`copy_from_slice` on mismatched lengths (panics for any length but 4), and
`from_le_bytes` let a 4-byte sequence's `0xF0` lead byte collide with
`EXTENDED_TAG`. All three are gone.

The payoff of packing width/class into the handle: `width()` and `class()` are
inherent, `const`, infallible and **context-free**, so layout, diffing, damage
and compositing are pure `u32` work. The arena is needed at exactly two
boundaries — intern on the way in, `Cluster` resolution on the way out.

**`is_empty()` is `is_inline() && payload == 0`**, not `bits == 0`. With tag
bits populated, `Grapheme::EMPTY` and `CONTINUATION` are both non-zero words,
so the old `self.0 == 0` answered `false` for the two constants named after
emptiness. Extended slot 0 is a real cluster and is never empty.

**`Cluster` exists because nothing can return `&str` for both kinds.** An
extended handle borrows from the arena; an inline one has no bytes stored
anywhere and must materialise its scalar. So `GraphemeContext::get` returns
`Option<Cluster<'_>>`, which derefs to `str`. Its repr is **private** —
that is what makes `as_str`'s `from_utf8_unchecked` sound, since `Inline` bytes
can only come from `char::encode_utf8`. `EMPTY`/`CONTINUATION` resolve to
`Cluster::EMPTY`, so writing one emits nothing rather than a stray NUL. Equality
and `Hash` are by *content*, never representation.

**One classification policy, in `classifier.rs`.** `GraphemeClassifier::char` /
`::str` are the only places width and class are decided, and the cluster one
delegates to the scalar one for single-scalar input — the
invariant being that the same text must mint the same handle whether it went
inline or through the arena. It previously did not: `char` and the arena's
private `classify_char` disagreed about `Combining`, which silently broke
`PartialEq` on handles (and with it cell diffing). `Grapheme::from_ascii` is the
one duplicate, because it must be `const` and `unicode_width` isn't;
`ascii_agrees_with_classify_char` pins the two together over all 128 bytes.
Control is tested **before** whitespace — `'\t'`/`'\n'` are both, and a cell
holding one is a bug that should render as a replacement. `GraphemeClass::Emoji`
comes from ZWJ/VS16 evidence, a regional-indicator pair, **or** the Unicode
`Emoji_Presentation` property — so a bare `'🎉'` is `(2, Emoji)`, not `Text`.
(This doc and `class.rs` both claimed the opposite, and that there was no
emoji-property table in-tree; the classifier has consulted `EmojiPresentation`
all along. Nothing branches on the variant, which is why the drift survived.)

It drifted a **second** time and in exactly the predicted way: `cluster`
had migrated into `<str as Source>::classify` and `<char as Source>::classify`
grew its own copy of the scalar rules that tested whitespace *before* control.
So `'\n'` classified `(1, Whitespace)` through the source seam while the same
`'\n'` minted through `Grapheme::from_ascii` came out `(0, Control)` — two
handles for one scalar, which is the `PartialEq` break the single-policy rule
exists to prevent (`a_single_scalar_cluster_matches_the_scalar` was failing
in-tree). Both functions are back in `class.rs`, and the seam that used to hold
the per-type copies is now the `Source` *enum*, whose single `classify` is the
only caller — there is no longer a per-type impl that *could* restate them. Two related fixes in the same pass: `<Grapheme as Source>::classify`
re-derived from the payload instead of reading the tag bits, so an interned ZWJ
sequence round-tripped as `Text` (losing `Emoji`) and an extended handle had no
scalar to re-derive from at all — it reads the tag bits now, which is the entire
point of packing them into the handle. And
`<str as Source>::is_control` scanned the whole cluster; a control is always its
own cluster, so only the base scalar can decide, which makes the
`Sources::sources` filter O(1) per cluster.

**Both of those regressed, and one of them was a stack overflow.** The fix above
was written `(self.display_width(), self.class())` inside
`impl AsSource for Grapheme` — and there `self` is a `&Grapheme`, so
`self.class()` does *not* reach the inherent by-value `Grapheme::class`. The
trait's own provided `class(&self)` matches by value at the first autoderef
step and wins; it calls `classify`, which is the method being defined. Every
`Grapheme` fed back in as a source recursed until the stack died
(`grapheme::tests::debug_output` aborted the whole test binary, taking the rest
of the suite's results with it — which is why the other failures below went
unnoticed). Both calls are now spelled `Grapheme::display_width(*self)` /
`Grapheme::class(*self)`. The rule to keep: **inside an `AsSource` impl, every
call to an inherent method of the same name must be fully qualified** — the
receiver is a reference, and the trait method is the better match.
Meanwhile `<str as AsSource>::is_control` had gone back to
`chars().any(char::is_control)` — the O(cluster) full scan, which also answered
`false` for `""` where the contract is `true` (an empty cluster paints nothing).
It is `chars().next().is_none_or(char::is_control)` now, and dropping the scan
is worth −46% on `segment/into_sources_ascii_120` by itself.

**`AsSource::extended` panicked instead of substituting.** Its whole contract is
`try_extended` with `Grapheme::REPLACEMENT` swapped in for a cluster the context
won't take — that is what keeps a row's columns aligned when an arena refuses —
but it was a copy of `inline`'s `unwrap_or_else(|_| panic!(...))`, so
`GraphemeContextExt::insert` and `Source::extended` aborted on exactly the input
they exist to absorb. `inline` stays panicking (it is the lossless tier and has
no context to intern into); only `extended` substitutes.

The cluster path also stops scanning the moment it sees ZWJ or VS16 (nothing
later can change a `(2, Emoji)` answer) and short-circuits single-scalar input
to the scalar path. That fast path existed before but was dead: it read
`self.floor_char_boundary(0) == self.len()`, which is `0 == len` — true only for
the empty string, already handled. The `VS15` match arm was also duplicated.

#### How the classifier gets to an answer (`classifier.rs`)

Above Latin-1 the answer comes from ICU property tries, and a trie probe is
~4.5ns. The original code made **five** of them — `General_Category`,
`White_Space`, `Grapheme_Cluster_Break`, `East_Asian_Width`,
`Emoji_Presentation` — unconditionally, for every character. It now makes one
and then *guards* the rest with what that one said:

- **`White_Space` is gone entirely.** Above ASCII it is exactly `Zs ∪ Zl ∪ Zp`;
  the only other white space up there is `U+0085`, which is `Cc` and already
  returned as a control. So the category lookup subsumes the set, and the
  `ws` field came off the struct.
- **`Mn`/`Me` return `Combining` straight from the category.** `Grapheme_Extend`
  is *defined* as `Me + Mn + Other_Grapheme_Extend`, so the cluster-break trie
  could only agree.
- **`may_compose(category, code)`** gates the cluster-break probe on the
  categories that can still be `Extend`/`V`/`T` once the above have returned:
  `Mc`, `Sk`, `Lm`, and `Lo` narrowed to `COMPOSING_LETTER_BLOCKS`. That last
  narrowing is the CJK win — jamo are `Lo`, and so is every ideograph.
- **`Emoji_Presentation ⊆ Wide ∪ Regional_Indicator`**, so a narrow non-RI
  character needs no set probe. That is what takes the cost off Greek, Cyrillic,
  Arabic, Hebrew, Thai and Devanagari.
- **`Regional_Indicator` is replaced, not guarded** — it is the block
  `U+1F1E6..=U+1F1FF` by definition, so the cluster path range-tests instead of
  probing.

**Every guard is a superset, never a substitute**, so one that is too generous
costs a lookup and can never change an answer. That is the property the tests
pin, and they pin it *exhaustively*: `the_fast_paths_agree_with_the_slow_ones`
re-implements the original five-lookup classifier as an oracle and compares it
against the real one for all of `U+0000..=U+10FFFF`, and
`the_prefilters_never_hide_a_property` walks the same space asserting each
containment separately so a Unicode data bump reports *which* assumption broke.
Both are worth their runtime (~1.4s): guessing the ranges by hand got two of
them wrong on the first attempt — `Emoji_Presentation` is **not** a subset of
Wide (the regional indicators are narrow), and `Lo` composers are **not** only
Hangul (Kirat Rai's vowel signs are `Lo` and `Extend`). Both were found by the
oracle, not by reasoning.

**The table runs to `U+00FF`, not `U+007F`.** 256 more bytes removes all five
lookups from every accented Latin character; `é` cost 17.7ns against ASCII's
0.2ns purely for sitting one byte higher. `GraphemeClassifier::str` decodes a
two-byte Latin-1 scalar itself for the same reason, so `"é"` never touches the
lazy Unicode data either. The upper half is hand-written policy —
`the_latin1_table_agrees_with_the_unicode_tables` checks all 256 entries against
the real property data, the same deal `Grapheme::from_ascii` already had.

Two things deliberately **not** changed: `U+3000` IDEOGRAPHIC SPACE stays
whitespace at width 1 (the old `White_Space`-before-`East_Asian_Width` ordering
said so, and width policy is frozen into every minted handle — changing it is a
format break, not a cleanup); and `Emoji_Presentation` stays consulted, because
dropping it would reclass every bare emoji.

**`char_impl`/`cluster_impl` are `#[inline(never)]`, and that is measured** —
same category of decision as the `#[cold]` on `Arena::intern`. They are the slow
paths (Latin-1 is answered from the table before either is called), and once
`char_impl` grew the guard logic, inlining it pushed the *table lookup* out of
the callers: `drawing/put_ascii` went 2.92ns → 3.11ns and
`buffer/set_screen_ascii_120x40` 11.65µs → 12.25µs from nothing but this
function getting bigger. Out of line they sit at 2.57ns and 10.96µs — ahead of
where they started. The ASCII path's cost is decided by what the caller can
hold, so the guard is to keep this code out of it.

**DRY split, the `io::Read` shape.** `GraphemeContext`/`GraphemeContextMut`
declare only primitives — `get`/`len` and `intern(&mut self, cluster: &str)` —
and everything derivable (`get_or`, `contains`, `is_empty`) is a provided
method, written once. Bring the trait into scope to use them. The generic
conveniences that take `impl IntoSource` (`try_insert`, `insert`,
`try_insert_all`) live on the separate blanket **`GraphemeContextExt`**, and
that split is load-bearing: a generic method costs `dyn` compatibility, which
these traits' own docs advertise. Both were silently *not* dyn-compatible —
`GraphemeContextMut::try_intern` took `impl IntoSource`, and `get_or` took
`impl Into<Cluster>` — until `works_through_dyn` was written to actually spell
`&mut dyn GraphemeContextMut`. `get_or`'s fallback is now a plain `&str`.
The two `Index` impls were deleted: `Index` must return a reference, which
inline handles cannot provide, so it could never express the whole API.

**The inline-or-intern policy is not on the context**; it is
`Source::try_extended`, written once, and `intern` is the unconditional
primitive it falls back to. `Arena::intern` still guards its own invariant —
single-scalar text returns the *inline* handle rather than consuming a slot,
whoever called it — because equal text must mint equal handles or cell diffing
compares unequal `u32`s for the same glyph. `#[cold]` on that body is measured,
not decorative (see the benchmarks section).

The arena is **append-only** and interning. A free list implies refcounting
(dedup + free means one holder's release dangles another's handle) with an
unclosable ABA hole (no spare bits for a generation counter), and the deciding
argument was propagation cost — refcounts mean every cell overwrite, everywhere,
forever, must release what it replaced. Growth is bounded by cluster *diversity*,
not text volume; `clear()` is the pressure valve. `Arena::MAX_LEN` (256 bytes)
is the ZWJ-bomb guard.

#### The two seams: `Source`/`AsSource` (one) and `IntoSources`/`Graphemes` (many)

**`Source<'a>` is an enum, not a trait** — `Char(char)`, `Str(&str)`,
`Grapheme(Grapheme)`. Every source-side policy is an inherent method on it
(`classify`, `is_control`, `try_inline`, `try_extended`, `extended`, `inline`),
so it exists exactly once. The predecessor was a `Source` *trait* restating the
policy per input type, and it drifted twice in-tree — `char` and `&str`
disagreeing about whether `'\n'` was whitespace or a control, which mints two
handles for one scalar and silently breaks the handle equality cell diffing
runs on. `AsSource` is now conversion only (`fn into_source(&self) ->
Source<'_>`), one line per impl: `char`, `u8`, `str`, `String`, `Grapheme`,
`Cluster`, `Source`, and a blanket for `&S`. A new input type can no longer get
classification wrong; it can only convert wrong, which is loud.

The `&self` receiver (not `self`) is what lets owned containers (`Vec<String>`)
participate: conversion borrows, minting consumes the borrow inside the call.
It is also why the adaptors call `into_source()` *inside* the loop body — a
`Source<'_>` held across iterator items would dangle.

**`IntoSources<Via>` carries an inference marker**, and the marker is forced by
coherence, not taste. The three input families cannot be one impl:
`ViaIterator` (any `IntoIterator` whose items are `AsSource`), `ViaText`
(`&str`, `&String`, `&Cow<str>`, segmented into clusters), `ViaSource` (`char`,
`u8`, `Grapheme`, `Cluster`, `Source` — a run of one). A blanket
`impl<I: IntoIterator<Item: IntoSource>> IntoSources for I` **plus**
`impl IntoSources for &str` is E0119: rustc refuses it because upstream could
add `IntoIterator for &str` in a future release. Verified with a minimal repro
before committing to the design; the same objection kills a blanket over
`Iterator`, so the choice was this or enumerating containers forever and
wrapping every ad-hoc iterator by hand. Distinct `Via` types make the impls
disjoint by construction and each type belongs to exactly one family, so
inference always has a single candidate. The cost is one extra parameter on
consumers: `fn write<S: IntoSources<K>, K>(sources: S, ..)`. Callers never name
`K`.

Owned `String` is deliberately **not** `IntoSources`: the cluster iterator
borrows from the text, so an owned one would need a lending iterator or an
allocation per cluster. Pass `&text`, as with `&Vec` vs `Vec`.

**`Graphemes<I, C>` carries the context**, which is the whole ergonomic point:
consumers take sources and **no `&mut Arena` parameter**. `Buffer::set_line(5,
"abc", None)` mints inline; `Buffer::set_line(5, Graphemes::extended(text,
&mut arena), None)` interns. It holds `C: GraphemeContextMut` *by value* —
blanket impls make `&mut Arena` a context — so there is no `Option`, no extra
lifetime parameter, and `.with_context(arena)` can change `C` after the fact
(`sources.into_graphemes().with_context(&mut *self.arena)` is the idiom in the
drawing contexts). Since it is an `Iterator<Item = Grapheme>` and `Grapheme` is
`AsSource`, it satisfies `IntoSources` through the ordinary iterator impl —
no special case downstream, and re-wrapping one is free because a handle passes
through minting unchanged. `Graphemes::{inline, extended}` are the lossy tiers
(`Grapheme::REPLACEMENT` substituted); `try_inline`/`try_extended` return
`TryGraphemes`, whose items are `Result`. Symmetric with `Grapheme::{inline,
try_inline, extended, try_extended}` for the one-grapheme case.

**`IntoSources`' primitive is `into_sources()`, not `iter()`** — a bug fix, not
taste. The method takes `self` **by value**, while every container it is
implemented for has an inherent `iter` taking `&self`; for a receiver like
`&Vec<S>` the by-value trait method is the *better* match, so `self.iter()`
inside the impl resolved back to itself. Three impls recursed until the stack
died, invisibly, because `mise.toml` sets `RUSTFLAGS=-Awarnings` workspace-wide.
The same shadowing rule bit again in `cells.rs`: `CellsExt::iter` was
*unreachable* by method syntax, since the inherent `<[T]>::iter` wins on any
slice — so every `row.iter()` in the crate got the raw cell iterator,
continuations and all, while reading as though it skipped them. It is now
`graphemes()`, and the two edge finders spell `<[Cell]>::iter(self)`.

**Where controls are dropped, and why it is two places.** `into_sources()` is
the raw primitive (nothing filtered). `sources()` drops them at the *source*
level, one `Source::is_control` per item, for callers that want the text back.
`Graphemes` drops them **after** minting, on the handle's class tag. That looks
like the wasteful order and is the cheap one: the mint classified anyway, so
the tag bit is already paid for, while re-testing the source classifies twice —
424ns against 180ns on a 120-column ASCII row, measured, i.e. the per-frame
text cost doubled. A revision that filtered before minting had exactly that
regression.

**`CellsExt::write` could not write an extended cluster at all**, and worse,
stopped the row when it met one: it resolved handles with no context, so the
first multi-scalar cluster returned `AllocationRequested` and the write returned
early — a paragraph containing one family emoji silently lost everything after
it. The context now rides in with the sources, so there is no arena parameter
and no arena-less second tier (`write_inline` is gone); a cluster with no
context becomes `Grapheme::REPLACEMENT`, which keeps one cell per cluster so the
text after it is neither dropped (shifts the rest left) nor truncated (loses the
tail). Tests in `cells.rs`.

More in the same area. `Cells::last`/`right_edge` is documented as the last cell
that must be **drawn** but was `rposition(Cell::is_empty)` — the last *blank*,
the opposite answer; and once fixed it was still `rposition` over the
grapheme-skipping iterator, whose index counts *graphemes*, so every column
after a row's first wide grapheme came back short by one per continuation. Both
edges now walk the raw slice, where an index is a column. `Cells` (the iterator)
shared one cursor between `next` and `next_back`, so `next_back` read
`cells[front - 1]` — the *first* cell of a fresh iterator — and then underflowed
through zero; it now has separate cursors. It also claimed `ExactSizeIterator`
while its own `size_hint` returned `(0, Some(n))`; `rposition` trusts `len()`
enough to assert on it, which is how this surfaced. `Cells::write_cells` passed
the caller's `style` straight through, dropping every cell's own style, when
cells' styles *are* content. And `BufferDrawingContext::text` ran to
`buffer.width` rather
than `clip.right()`, so text escaped every clip rect narrower than the buffer,
i.e. every nested element — `Canvas::text`'s doc comment already described this
bug in the old path. `BufferDrawingContext::put` also had no width guard while
calling `set_grapheme_unchecked`, which slices `index..index + width` through
`get_many_unchecked_mut`: a wide grapheme in the last column spilled into the
next row, and in the buffer's final cell, out of the allocation.

Two more in the same sweep. `Cluster::from_byte` built a `Repr::Inline` from
*any* byte, so a byte `>= 0x80` produced a `Cluster` whose `as_str` —
`from_utf8_unchecked` over invalid UTF-8 — was **UB**, not merely a wrong glyph.
It now asserts ASCII in `const`, matching `Grapheme::from_ascii`'s contract. And
`Cluster::as_char` read the inline buffer as `u32::from_ne_bytes`, which is not
a UTF-8 decode at all: `None` for every one-, two- and three-byte scalar (the
`try_into` fails) and a garbage scalar for four-byte ones. It decodes the text
now, since `Inline` is *how* the bytes are stored, not how many scalars they
encode.

`Source::as_cluster` returns `Option` — an extended handle has no text of its
own, and the old unconditional `.unwrap()` was a live panic reachable from
`Arena::try_insert(some_extended_handle)`. `Source::len` likewise reports 0
there rather than `Option`, since its only consumer is an error's `len` field.

`Cell::new` is no longer `const`. Only ASCII classifies at compile time, so the
`[const] IntoSource` bound could never cover `Cell::new('中')`; the const half
is now the explicit `Cell::from_ascii`. Nothing in the tree built a `Cell` from
a non-ASCII literal in a const context.

`GraphemeKind` (`Inline`/`Extended`) was deleted — it duplicated
`is_inline()`/`is_extended()` as an enum, and its only consumer had an
`_ => unreachable!()` arm on a two-variant match.

#### The text→cells pipeline, measured (`benches/graphemes.rs`, `benches/pipeline.rs`)

Two criterion suites: `graphemes` covers per-cluster costs (classify / mint /
segment / intern), `pipeline` covers per-frame ones (buffer writes, drawing
context, document measure + paint). `graphemes` is where to look first — a
120×40 frame is 4800 cells, so a nanosecond per cluster is 5µs a frame.
**Measured noise floor is ±1.2% for a re-run of the same binary**, and a few
percent more build-to-build from code layout, so read anything under ~5% as
nothing.

What the first run found, and what changed:

- **UAX #29 segmentation was 82% of the whole stage.** Segmenting a 130-column
  ASCII row cost 1.31µs while *classifying every character in it* cost 56ns.
  `<&str as IntoSources>::Iter` is `Clusters`, an enum with an ASCII fast path:
  all-ASCII text has one cluster per byte, so it skips the segmenter entirely —
  1.31µs → 133ns (−90%), and a full row of handles 1.59µs → 180ns (−89%). It
  was lost once, in the `AsSource` rewrite, when `&str` went back to plain
  `graphemes(true)`; the numbers above are the standing check that it is still
  there. The `\r` check is the load-bearing part: GB3 joins
  CRLF into *one* cluster, so ASCII alone does not license one-byte-per-cluster.
  `the_ascii_fast_path_agrees_with_segmentation` pins both directions against
  `graphemes(true)`. Non-ASCII pays ~1% for the probe.

  **And the `\r` check did not actually look at most of the string.** Both bulk
  loops in `is_ascii_without_cr` — the word-at-a-time one and the SSE2 one —
  tested only the high bit and left `\r` to the scalar remainder, so a `\r`
  anywhere inside a full chunk slipped through: *every* string of 8 bytes or
  more with an early CRLF took the one-byte-per-cluster path and split it into
  two clusters, which is the single case the check exists to prevent. The
  existing test never caught it because every string in it is shorter than one
  chunk. The `\r` test now rides along in the same word/vector math — the
  has-a-zero-byte trick on `word ^ 0x0d0d…0d`, and `_mm_cmpeq_epi8` OR'd into
  the mask the non-ASCII check already produces — and
  `crlf_is_one_cluster_at_every_length` walks the lengths that put a `\r` in
  each loop in turn. (While in there: the SSE2 helper was `cfg`-gated but called
  unconditionally, so the crate did not build on any non-x86_64 target. The
  portable word scan is now the fallback *and* the tail of the vector one.)
- **ASCII classification paid for a `LazyLock`.** The ASCII table is a
  compile-time `const`, but it lived as a *field* on the lazily-initialised
  `GraphemeClassifier`, so every classify did an acquire load plus a branch plus
  a pointer hop to read it. It is now the free `classifier::ASCII` const, and
  `ascii`/`char`/`cluster` all test ASCII *before* touching
  `global()` — 912ps → 204ps (−78%) per byte, and the ICU data is never
  initialised for pure-ASCII workloads.
- **`Grapheme::try_from_str` decoded UTF-8 twice** (`chars().next()` twice) to
  establish what a length check settles; a one-ASCII-byte short-circuit took
  `set_line_ascii_120` 523ns → 447ns (−15%).
- **A dedup hit reclassified the cluster it had already classified.** ~29ns of a
  41ns hit was re-deriving a ZWJ family's width and class, which the stored
  handle's tag bits already held. `Arena.spans: Vec<(u32,u32)>` became
  `slots: Vec<Slot>` carrying the minted `handle` alongside the span, and only a
  *miss* classifies — 41ns → 12ns (−70%) on the path every repaint takes.
  (`count()` therefore reports 12 bytes a slot, not 8.)
- **`#[cold]` on `Arena::intern` is measured, not decorative.** Splitting the
  interning body out of the dispatch (now `Source::try_extended`) is what lets
  the inline-or-intern decision inline into callers; the attribute choice then matters, against a
  120-column ASCII `set_line` where the branch never runs: `#[cold]` 497ns,
  nothing 526ns, `#[inline(never)]` 559ns. Forbidding the inline is the *worst*
  option — the caller sets up a real call it almost never takes.
- **`DrawingContext::rect` filled cell-by-cell.** 4800 cells through
  `set_grapheme` cost 3.8µs against 0.9µs for the memset `Buffer::clear` does
  over the same cells. It now takes one row slice at a time (`fill` when the
  style is definite, one pass when it must preserve existing styles) —
  3.77µs → 918ns (−76%).
- **`borders` re-classified its box-drawing chars per cell.** A border is
  O(perimeter) `put`s and each `put` interned a `char`, meaning five ICU trie
  lookups to re-derive that `'─'` is one cell of `Text`. The eight symbols are
  now minted once before the edge loops; since `Grapheme` is itself an
  `AsSource` whose `classify` reads its own tag bits, hoisting is the whole
  fix. Paint
  −7%. (Both `put` impls also classified *twice* — `display_width()` then
  `arena.insert()` — now once, reading the width off the handle.)

- **Classification above ASCII made five trie probes to answer one question.**
  Guarding four of them on the first one's result (see "How the classifier gets
  to an answer" above) and extending the const table through Latin-1:
  `latin1_char` 17.7ns → 0.31ns (−98%), `cjk_char` 23.2 → 17.2ns, `emoji_char`
  24.0 → 14.9ns, `combining_char` 7.57 → 1.82ns (−76%), `cluster_zwj_family`
  33.6 → 17.4ns (−45%), `cluster_flag` 31.1 → 17.7ns (−43%). At frame scale:
  `paint/paint_5x4_120x40` 7.22 → 4.40µs and `paint/paint_10x8_240x80` 28.2 →
  16.7µs, both **−39%**; `drawing/text_full_screen_120x40` −13%,
  `drawing/text_ascii_row_120` −14%, `buffer/set_line_ascii_120` −10%,
  `drawing/put_ascii` −10%, `text_unicode_row` −10%.
- **`is_control` was the cost of `into_sources`, not segmentation.** Restoring
  the base-scalar-only rule (see above) took `segment/into_sources_ascii_120`
  240 → 129ns (−46%) and `into_sources_unicode` 2.25 → 1.37µs (−39%).

Read the ASCII picture off the *render* suite, not `classify/ascii_byte`: at
~210ps that microbenchmark moves several percent from code layout alone, and it
moved in the opposite direction to `set_line_ascii_120` between two builds of
the same change. Machine noise also swamps `buffer/clear`, `resize`,
`rect_fill` and `measure_cold` — those swung 15–64% between two runs of one
binary while the text benches held to ±1%. Re-run before believing any of them.

**Still the dominant cost for non-ASCII text: UAX #29 segmentation.**
`into_sources_unicode` is 1.37µs of `interned_unicode`'s 1.67µs, i.e. ~82% —
the same ratio the ASCII fast path was built to escape, still fully paid by any
row with one non-ASCII character in it, because a single non-ASCII byte sends
the *whole* string down the general path. A per-run hybrid (walk ASCII bytes
directly, hand off to `GraphemeCursor` only around non-ASCII) is the obvious
next step and was deliberately not attempted here: it has to get GB3, GB9 and
GB9a right at every handoff and keep `DoubleEndedIterator` working, so it wants
its own oracle test against `unicode-segmentation` rather than a tail-end
change.

Not touched, and the biggest number in either suite: **`document/measure_cold_5x4`
is ~105µs**, 14× a full paint of the same tree. That is taffy plus the layout
pass, not the text pipeline.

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

## `kosmos::presenter` (`Presenter`, `Encoder`, `Commands`, `Scroll`, `Geometry`)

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

`Command::Scroll(Scroll)` wraps `Scroll` (`scroll_detector`) rather
than duplicating its fields — `ScrollDetection::detect` produces a `Scroll`
as a plain fact (top/bottom/by) before it becomes a wire command, since the
presenter also needs it as a model operation (`Scroll::apply`, which
delegates to `Buffer::scroll_region`; `Buffer` also has whole-buffer
`scroll_up(n)`/`scroll_down(n)` built on the same helper).

**`Geometry`** (`encoder.rs`) is the one mode switch the pipeline consults:
`Alternate` (alt screen — absolute addressing, every row exists),
`Primary` (absolute addressing, but rows below `scroll_height` must be
created by `\n`), `Inline` (relative-only — no CUP/VPA/HPA at all).
`EncoderOptions { screen, onlcr, capabilities }` replaced the old
`relative_cursor`/`alt_screen` bool pair; gates read as
`screen.is_alternate()` (insert-above queue, `\n`-forcing arm),
`screen.is_inline()` (origin park, first-move CR), `screen.is_absolute()`
(scroll detection, CUP recovery). `App` maps `SessionOptions.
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
{screen, onlcr, capabilities}` is pub; `App` sets `screen` from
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
  `Arena` and passes `&arena` down through `Commands`/`Encoder`) —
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
`Space` — the width/height *constraint* handed into a layout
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
`ranges`, `union`/`intersection`/`diff`/`symmetric_difference` (+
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
