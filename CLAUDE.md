# CLAUDE.md

A living document that documents the project's modules as they get worked on.

## `ansi`

### `ansi::events`

Terminal *input*: bytes → `Event` decoding plus the TTY/signal listener.

- `events.rs` — the `Event` model: `Key(KeyEvent)` (`Code` + `KeyKind::{Up,Down}` + `Meta` bitflags + `repeat`), `Pointer`, `Scroll`, `Resize`, `Focus`/`Blur`, `ColorScheme`, and a not-yet-finalized `Sequence` variant. Key codes use nested enums for groups: `Code::Media(MediaCode)`, `Code::Keypad(KeypadCode)`, `Code::Modifier(ModifierCode)`. `KeyEvent` deliberately has no `text` field.
- `parse.rs` — `Decoder::decode(&[u8]) -> (usize, Option<Event>)`, translated from charm's `ultraviolet` Go decoder (`parse.reference.go`, kept in-tree for diffing). Presses are `KeyKind::Down`; kitty "release"/"repeat" map to `KeyKind::Up` / `repeat: true`. Sequences we recognize but have no `Event` variant for (cursor-position reports, device attributes, mode reports, paste markers, OSC color/clipboard replies, DCS capability/version replies, kitty graphics, window ops) are consumed but yield `(n, None)`; their translated decode logic is preserved under `#[cfg(any())]` blocks tagged `@RESTORE(...)` so restoring a variant is a matter of deleting the attribute. Truncated input is currently also consumed-and-dropped — needs an `Incomplete` outcome once the streaming `Events` iterator exists.
- `listener.rs` — poll-based TTY + SIGWINCH listener; not yet wired to `Decoder`.

## `ui`

### `runtime` (`Runtime`, `Document`)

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
  `BufferDrawingContext`.
- `present()` — diffs back against front through `Presenter::present`,
  writes + flushes the frame, then swaps (front now holds what's on screen).
- `render()` = the three above, plus: if `invalidate()` was called since the
  last render, force a full relayout first (clears taffy's layout cache via
  `Document::invalidate`, which walks every node and does
  `computed.cache.clear(); computed.mark(Dirty::All)`).

Root sizing: `Document::new()` sizes the root `Length::MAX` on both axes (so
it fills whatever `Space` it's laid out against by default) — **not**
auto/shrink-wrap. Layout size vs. layout constraint are two different knobs:
`Length` (`Element::size`/`width`/`height`, in `layout/core/values.rs`) is a
style property resolved against the parent; `Space`/`Available`
(`Runtime::size`, in `layout/core/values.rs`) is the constraint the layout
pass is run under (`Available::Pixel(n)` / `Min` / `Max`, mirroring taffy's
`AvailableSpace`). Fullscreen mode uses `Space::from(runtime.size)`
(definite on both axes); an inline mode would use
`Space::new(width, Available::Max)` and read the computed root height back
out — nothing below `Runtime` currently resizes anything, so that's a clean
seam if/when inline mode gets built.

`resize()`/`clear()` on `Runtime` are one-stop: they propagate through
`DoubleBuffer` + `Presenter` + `Document` and call `invalidate()` so the next
`render()` picks it up — no separate "did you remember to relayout"
bookkeeping needed at call sites.

## `ui::presenter` (`Presenter`, `Encoder`, `Commands`, `ScrollOp`)

Frame pipeline: `DirtySpans` (cell-level diff) → `Coalesce` (merge small
gaps) → `Commands` (buffer diff → semantic `Command`s: `MoveTo`, `Style`,
`Grapheme`, `Scroll`) → `Encoder` (`Command` → cheapest real escape
sequence, using `CostModel` to pick between e.g. CUP vs CUF/CUB/BS).

`Presenter::present(prev, next, arena)` is the whole contract in one call:
brackets the frame in synchronized-output, detects+encodes a scroll (which
also mutates `prev` via `ScrollOp::apply_to` so the ordinary cell diff
produces the exposed-row residue for free), encodes the coalesced diff, and
**flushes**. It does not swap — the caller (`Runtime`) owns front/back and
swaps after `present` returns. `prev` is genuinely the caller's screen
model; `next` is read-only.

`Command::Scroll(ScrollOp)` wraps `ScrollOp` (`scroll_detection.rs`) rather
than duplicating its fields — `detect_scroll` produces a `ScrollOp` as a
plain fact (top/bottom/by) before it becomes a wire command, since the
presenter also needs it as a model operation (`apply_to`).

`Encoder` is the terminal-state model: `cursor: Cursor` (`Option<Point>` +
current `Style`), plus `width`/`height` it needs for two things — `\r\n` at
the bottom row would scroll the terminal (so it CUPs instead near
`height - 1`), and printing through the last column needs delayed-wrap
insurance (forgets the cursor once `x >= width`). It is *not* dumb about
screen geometry; screen geometry is terminal state, same category as cursor
position and SGR. `resize()` also forgets the cursor — a resize can
reflow/move content in terminal-specific ways the tracked position can't be
trusted through.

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

#### Layout: `Space` / `Available` (`layout/core/values.rs`)

`Available` is a 1:1 mirror of `taffy::AvailableSpace`: `Pixel(u32)`
(definite), `Min` (min-content), `Max` (max-content). `Space` is
`Size<Available>` — the width/height *constraint* handed into a layout
pass. Keep this distinct from `Length` (`Value`/`Percent`/`Auto`), which is
a *style property* on an element (`size`, `width`, `height`, `min_size`,
`max_size`). `Runtime`/`Document::compute_layout` only ever deals in
`Space`; elements only ever deal in `Length`.
