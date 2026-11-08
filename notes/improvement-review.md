# Review — from a rendering engine to a TUI toolkit

**Worktree:** `ansi.rs.experimental` @ `15123d7` ("wip")
**Size:** 75,449 Rust LOC across 280 files; 12 packages (4 root-workspace
members +
8 in the nested `crates/utils` workspace); 7 benches; 731 `#[test]` attributes.
**Method:** read the pipeline, layout, buffer, grapheme, terminal and decoder
code; ran `cargo check/test/doc`, `clippy`, `package`, and
`cargo bench --bench render -- --quick`; read every note in `notes/`.

This is a strong codebase. The rest of the document is deliberately about what
to change, so it is worth stating what is already working:

- The **vocabulary** is unusually clean: `Viewport` → `Content` →
  `Renderer` →
  `Presenter` → `Encoder`, each with one belief about the terminal, each stage
  named in the crate docs. `notes/possible-architecture.md` is a real design
  record, not a TODO list.
- The **hot paths are engineered**, not accidentally fast: 16-byte `Cell`,
  `u32` grapheme handles with width/class in tag bits, append-only deduping
  arena, span diff with cluster-boundary snapping, costed cursor-movement
  planning, scroll detection with a post-scroll re-diff, BCE-aware erasure.
- **Tests exist in the right places** (byte-exact encoder tests, randomized
  frame tests, model-based decoder tests) and the **documentation is far above
  the norm** for an experimental repo.
- The **crate split is right**: `ansi` (wire format), `terminal` (OS/session),
  `geometry` (math), `kosmos` (composition).

The problem is not the quality of the substrate. It is that the substrate is
finished to a much higher standard than the layer above it (which does not exist
yet), and the release/correctness scaffolding around it is red.

---

## 1. Snapshot of the current state

| Area                                 | State                                                                                                                              |
|--------------------------------------|------------------------------------------------------------------------------------------------------------------------------------|
| Build                                | `cargo check --workspace --all-targets` passes; one manifest warning (`smol` unused)                                               |
| Tests                                | **21 failing** across the workspace family: 16 unit + 5 doctests (one of the doctests is in the excluded `crates/utils` workspace) |
| Lints                                | `clippy` clean on a warm cache; both workspaces set `unsafe_op_in_unsafe_fn = "allow"`                                             |
| Packaging                            | **No crate can be packaged** (`cargo package` fails: path deps without `version`)                                                  |
| CI                                   | none                                                                                                                               |
| Coverage of `cargo test --workspace` | 4 of 12 packages (`crates/utils` is `exclude`d and has its own workspace)                                                          |
| Nightly surface                      | ~156 `#![feature(...)]` gates (ansi 37, kosmos 29, terminal 44, geometry 14, utils 32)                                             |
| Runtime                              | `App::render()` paints one frame; no event loop, no redraw scheduling, no headless harness                                         |
| Widgets                              | none — `ElementKind` is `Div \| Paragraph \| Span`                                                                                 |
| Demos                                | 3 examples; two render once and block on Ctrl+C; one enters a session and waits for `q`                                            |
| Docs                                 | excellent item docs, stale front page: README points at `crates/kosmos`, `-p ui`, `--bin ui`, and `canvas.rs`, none of which exist |
| Measured speed (120×40)              | paint 5.7 µs, full-screen ASCII 13.3 µs, warm measure 9.2 µs, cold measure 96 µs                                                   |

### The one-sentence diagnosis

> The rendering core is already fast enough (measured stages are 1–2 orders of
> magnitude inside a 16.6 ms frame); the constraints on "current state" are the
> missing application layer, reachable UB in safe APIs, disconnected capability
> detection, and a red, unreleasable workspace.

Spend the next quarter on capability and trust, not on nanoseconds. The
unmeasured stages (present/encode/write) are the ones to instrument before any
further optimization.

---

## 2. Radical bets

Ordered by leverage. Effort: **S** < 1 day, **M** 1–3 days, **L** 1–2 weeks,
**XL** > 2 weeks.

### 2.1 Make it an application runtime, not a frame function — **XL**

**Today** `Runtime` is a frame function. `App::render()` measures, paints, diffs
and
flushes once. The caller owns input, resize, redraw policy, teardown and panic
recovery. `examples/document.rs` renders once and calls `wait_for_ctrl_c()`;
there is no event loop anywhere in `src/`. `src/app/mod.rs` and `notes/NEXT.md`
mention a `Program`, but no such type exists.

**Why it matters** this is the difference between "a renderer I could use" and
"a TUI toolkit". It is also the test seam that makes every later feature
verifiable: once frames are driven by events, a `VirtualTerminal` can assert
what the terminal *would* show without a tty.

**Do**

- `App::run(|state, event| ControlFlow, view)` with frame-on-demand redraw and
  input batching. Coalesce resize events, add an explicit `request_redraw()`,
  and a frame budget (draw at most once per vsync/16 ms).
- Integrate `terminal::events` (already has `find`/`poll`/timeouts) rather than
  inventing another reader.
- Install a panic hook that restores modes/cursor before unwinding; make the
  teardown path part of the runtime, not of each `Drop` impl.
- `VirtualTerminal`: the `terminal` crate already has PTY primitives — drive
  the whole `Runtime` against an in-memory screen and expose the cell grid and
  the
  emitted bytes. This is the harness for snapshot tests and bug reports.

**First slice** `App::run` + `VirtualTerminal` + port one example to a clock
loop with a key that mutates the document tree.

**Success** a ~200-line interactive app with no hand-written event loop, and
integration tests that assert a frame without a terminal.

### 2.2 One content model — **L**

**Today** there are three ways to lay out: `Document` (taffy, retained),
`mono` (hand-rolled measure/layout/flex, ~1,100 LOC), and `Immediate` (a paint
closure). `mono` reimplements flex distribution and measurement, owns its own
tests, and cannot share styles or layers with `Document`.

**Why it matters** two layout engines diverge at the edges (rounding, baseline,
spacing) and double the maintenance. The examples also expose the ergonomic
cost of the retained model: every node needs an `ElementId` and an `At::Child`
at the insert site.

**Do**

- Pick one: either make `mono` a builder that emits `Document` nodes, or demote
  it (keep `Immediate` as the escape hatch) and delete its layout engine.
- Add declarative reconciliation: `document.update(|ui| { ui.div(...) })`, or an
  Elm-style `view(&state)`, diffing into the retained tree by position/key.
  This is the real answer to the "Program/Document API convergence" item in
  `notes/NEXT.md`, and it removes `ElementId` bookkeeping from simple apps.

**First slice** a `view` that rebuilds one subtree and reconciles children by
position; migrate one example; delete `mono::layout` if nothing regresses.

### 2.3 A widget layer — **XL**

**Today** `ElementKind` has three variants. There is no `Block`, `List`,
`Table`, `Tabs`, `TextInput`, `ScrollView`, focus, selection, or text editing.
The tree is a box model, not a UI toolkit. Every user of the library will
reimplement scrolling, list navigation and text input.

**Do**

-

`trait Widget { fn measure(&mut self); fn paint(&mut self, ...); fn event(&mut self, ...); }`
with state owned by the widget; `ElementKind::Widget(Box<dyn Widget>)`.

- Start with the four things every TUI rewrites: `TextInput`, `List`,
  `Table`, `Tabs`, plus `ScrollView` as a thin wrapper over the viewport.
- Add focus routing and key dispatch in the runtime from §2.1 (widgets without
  focus are just painted text).

**Caution** do §2.1 and §2.2 first. Building widgets on a content model you are
about to replace is the most expensive ordering mistake available here.

### 2.4 Stream spans straight to bytes — **M**

**Today** `Presenter::present` builds `Vec<RenderCommand>` — a `Move`, `Style`
and `Grapheme` command per changed run/cell — and `Encoder` walks that vec and
writes each grapheme/escape directly to `W`. `W` is usually `StdoutLock`, which
is line-buffered: writing a full frame means thousands of `write_all` calls
through `LineWriter` and a flush.

**Why it matters** three wins in one refactor: (a) one pass and no per-cell
command objects, (b) one `write_all` per frame from a reusable byte buffer
instead of thousands of small writes, (c) a pure `render_to_bytes(front, back)`
function that is trivial to snapshot, fuzz and reuse for a web/SVG backend.

**Do**

- Introduce a `RenderSink`/`EncoderSink` trait: `Vec<RenderCommand>` becomes the
  test/debug sink; the production path is `Spans → encode → frame buffer`.
- Keep the command IR if it earns its keep for tests — just don't make it the
  production intermediate.
- Encode into a reusable `Vec<u8>` and `write_all` + `flush` once. This also
  removes the `from_utf8_unchecked` in `Encoder::take_last`.
- Add the missing end-to-end benchmark first (present + encode a 120×40 frame
  with ~5% damage); there is no present/encode/full-pipeline bench today.

**First slice** benchmark the current path, then swap the encoder's inner write
for a `Vec<u8>` scratch and re-measure before deleting the IR.

### 2.5 One capability model, actually connected — **M**

**Today** there are two `Capabilities` types with no bridge:

- `terminal::Capabilities` (`crates/terminal/src/capabilities.rs`, 2.3k lines):
  a profile detector (kitty, wezterm, tmux, screen, Windows Terminal, true
  color, box drawing, emoji, sync output, kitty keyboard, …), built from
  `TERM`/`TERM_PROGRAM`/`COLORTERM`/`WT_SESSION`/multiplexer vars.
- `ansi::Capabilities` (`crates/ansi/src/capabilities.rs`, 86 lines): a 16-bit
  set of optional sequences (VPA/HPA/CHT/REP/SU/SD/…), detected from a static
  `$TERM` table.

`Runtime`/`Renderer` consume only `ansi::Capabilities`, defaulted by
`Capabilities::env()`. Nothing in `kosmos` calls the 2.3k-line detector. As a
result:

- **Truecolor is never downgraded.** `Color::convert` and `ColorProfile` exist
  (`crates/ansi/src/core/color/conversion.rs:66`) but the encoder never calls
  them; an RGB SGR is emitted even on a 256-color terminal or `linux` console.
- **Synchronized output is never emitted.** `Mode::SynchronizedOutput` exists
  (`crates/ansi/src/escape/mode/mode.rs:349`) and `terminal` detects it, but
  `Renderer::render` does not wrap a frame in `CSI ? 2026 h/l`. This is the
  single cheapest visual-quality win for a full-screen TUI.
- **Glyph fallbacks are not selected.** `unicode_box_drawing`/`double_width` are
  detected but styles/symbols never consult them.

**Do**

- Collapse to one model, or add a deliberate bridge:
  `terminal::Capabilities::from_env().sequence_support()` →
  `ansi::Capabilities`,
  plus a color profile. Rename to remove the ambiguity (`SequenceSupport` vs
  `TerminalProfile`).
- Own the detected profile in `Runtime` and push it into
  renderer/encoder/session.
- Emit sync-output begin/end around each frame when supported; convert colors
  through the profile at style-encode time; use glyph fallbacks where symbols
  are drawn.
- Then the next tier: live DA1/DSR negotiation (already the roadmap item).

### 2.6 A stable-Rust core — **L**

**Today** the workspace has ~156 `#![feature(...)]` gates and no stable build.
`ansi` uses `str_internals` (compiler-internal), `generic_const_exprs`,
`try_trait_v2`, `const_heap`, `const_closures`, etc. The README pins nightly.

**Why it matters** this blocks crates.io/docs.rs users, contributors, most CI
images, and makes every toolchain bump a risk. It is the largest ecosystem
unlock after publishing.

**Do**

- Split `#[cfg(feature = "nightly")]` from the default build. Keep the
  const-heavy/experimental APIs behind the feature; make the paint/diff/encode
  pipeline build on stable.
- Delete or isolate compiler-internal features first (`str_internals`), then
  inventory the rest: each gate needs a one-line reason and an owner. Many are
  probably "nice const ergonomics" rather than load-bearing.
- CI on stable for the non-nightly feature set, nightly for the full one.

**First slice** an inventory table (feature → why → cost to remove) and the ten
cheapest deletions; add a stable `cargo check -p ansi --no-default-features`.

---

## 3. Refinements (high leverage, smaller)

### 3.1 Soundness: UB is reachable from safe code — **M, P0**

These are not theoretical; they are safe public functions that can construct
out-of-bounds references.

- **`Buffer::from_strings`** (`src/buffer/buffer.rs:129`) loops over every input
  line and calls `get_many_unchecked_mut(Row(y))` (`:136`). With more lines than
  `height`, `Row` resolves to `y*width..y*width+width` with no clamp
  (`crates/geometry/src/traits/resolve.rs:255`), and
  `SliceIndex::get_unchecked_mut` produces an out-of-bounds slice — then
  `CellsExt::write` writes cells through it. Heap corruption from a safe
  constructor.
- **`Buffer::text_unchecked` / `line_unchecked`** (`src/buffer/buffer.rs:466`,
  `:498`) are safe `pub fn`s wrapping unchecked access. Their "unchecked"
  sibling `put_unchecked` (`:419`) uses checked slicing, so the family is
  inconsistent as well as unsound.
- **`BufferSurface::{put, text}`** (`src/renderer/painter/buffer_surface.rs:50`,
  `:63`) are safe `Surface` impls calling those. The `Surface` trait says
  "callers must pass only positions that fit" (`surface.rs:10`) but it is not
  `unsafe`, and `BufferSurface` is public.
- **`Encoder::take_last`** (`src/renderer/encoder/encoder.rs:476`) does
  `str::from_utf8_unchecked` on the buffer, while `get_mut()` (`:59`) is public:
  a caller can write invalid UTF-8 through the safe API and the `Encoder`
  dereferences it as a `str`.
- **`Parameterized for &P / &mut P`**
  (`crates/ansi/src/core/parameters/parameterized.rs:324`,
  `:343`) are public impls whose `into_inner` is `panic!("")` / `todo!()`.
- `unsafe_op_in_unsafe_fn = "allow"` in both workspaces; no Miri job.

**Fix** make the unchecked family `unsafe fn` (or delete it and keep the checked
API), bounds-check `from_strings`, replace `take_last` with
`String::from_utf8`/bytes, add `#![deny(unsafe_op_in_unsafe_fn)]`, and run Miri
over `ansi`/`kosmos` unit tests in CI. Add a `from_strings` regression test with
more lines than rows.

### 3.2 Green baseline, CI, one workspace — **M, P0**

The suite is red, and the red is a mix of real defects and tests that encode
the previous semantics:

| Failure                       | Where                                                                            | Reading                                                                                          |
|-------------------------------|----------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------|
| 6 `ansi` decoder/parser tests | `crates/ansi/src/decoder/decode.rs:113,430,469`, `parser/parser.rs:146`          | Tests use `Draining` (streaming) where they expect `Flushing`, plus the known empty-DCS-data bug |
| 7 `kosmos` tests              | inline origin off-by-one; `layout_context.rs:310/316` `todo!()`                  | Real inline bug + a `todo!()` on taffy's absolute-hoisting path                                  |
| 3 `terminal` tests            | `session.rs:502` `ResourceBusy`, `:521` reverse-mode assertion, `tty_ops.rs:143` | Global session latch races the test runner; `Modes::reverse` disagrees with `is_reset`           |
| 4 `terminal` doctests         | `ops/fd_ops.rs`, `pty.rs`                                                        | Docs use private module paths (`terminal::ops::fd_ops`)                                          |
| 1 `utils` doctest             | `crates/utils/src/incremental.rs:11`                                             | Unclosed four-backtick fence                                                                     |

The inline bug is worth spelling out because it will bite users on every
resize: `Viewport::inline` adds `+1` to the anchor row (`viewport.rs:142`),
`reanchor` adds `+1` again (`:231`), and `App::resize` calls
`reanchor(self.viewport.origin())` (`src/app/app.rs:235`) — so the band drifts
down one row per resize. `reanchor` also clamps against `self.height()` (the
band's solved height) instead of the window height, which is how a band at row
20 became row 7 in the failing test. The three viewport tests expect the old
"origin == anchor" semantics (`:513`, `:549`, `:561`). `notes/frame-log.md`'s
"The prompt row" already names the right resolution: decide once, in one
placement type, whether the input is the cursor row or the band's top row, and
make `reanchor(origin)` idempotent.

Also: `Cargo.toml:45` excludes `crates/utils`, so the root `cargo test
--workspace` runs 4 of 12 packages. Pick one workspace (members or an explicit
`xtask test-all`), add a CI matrix (fmt, clippy, test, doc, package, deny,
bench smoke), and make `main` green before the next refactor. The `todo!()` at
`layout_context.rs:310/316` must either be implemented or rejected with a clear
error — a `todo!()` on a path that the `Stylize::absolute()` builder (used in
`examples/document.rs`) exercises is a runtime panic in a documented feature.

### 3.3 Make the crates publishable — **S**

`cargo package -p geometry` and `-p ansi` fail today:

```
error: all dependencies must have a version requirement specified when packaging.
dependency `number` does not specify a version
```

There is no `LICENSE` file, no `description`/`license`/`repository` on the
member manifests, and no `docs.rs` metadata. The root package is `kosmos` at the
repo root while the README documents `crates/kosmos`; the README also tells
users to run `cargo bench -p ui` and `cargo run --bin ui`, neither of which
exists, and `examples/document.rs` points at a missing `canvas.rs`.

**Fix** put `version` next to every `path` dependency, add the LICENSE and
per-crate metadata, choose the package layout (move `kosmos` to `crates/kosmos`
or update the README), and publish a 0.1 of `ansi` and `geometry` as a test of
the story. A published `ansi` is a useful crate on its own and a funnel into
`kosmos`.

### 3.4 Inline scrollback is the flagship — **L**

`notes/frame-log.md` and `notes/NEXT.md` already plan this; the point of this
review is to elevate it. Bottom-anchored inline output that *deposits* rows into
scrollback as they leave the band is the one capability no other Rust TUI has
cleanly, and it is the natural fit for the LLM/agent CLI audience. The missing
primitives are concrete:

- `BufferView` (a borrowed sub-rectangle) — planned in `NEXT.md`, not present.
- styled `insert_above` — `Presenter::insert_above` does not exist at all.
- cell-run → ANSI string — `Buffer::to_string` is plain text only
  (`src/buffer/buffer.rs:742`).
- user-controlled scroll offset — `Viewport` policy is always
  bottom-anchored.
- `FrameLog` — planned, not present.

Do it as one milestone with §2.1, with a demo that streams an LLM-style log and
lets the user scroll back. That demo is the README GIF.

### 3.5 Damage and layers: decide, don't maintain — **M**

`notes/NEXT.md` still discusses `Layout::dirty`/`Layer::dirty` and
`Layer::clip`, but those fields/methods no longer exist in the code — the design
record has drifted. More importantly, `Document::paint` clears the back buffer
and repaints every element every frame, and `Presenter` scans every cell every
frame. For 120×40 that is cheap (paint 5.7 µs), so this is not a performance
emergency; it is a capability question. If you want composition layers, clipping
and overlays, you need retained layer surfaces and damage propagation. If you
don't, delete the leftover layer machinery and document "every frame is a full
repaint". Either is fine; the current half-state is not.

### 3.6 Encoder buffering and arena interning — **S/M**

- Add a reusable `Vec<u8>` to `Encoder` and `write_all` once per frame (see
  2.4). It also gives you a natural place for sync-output framing and
  `FrameStats`.
- `Arena::index` is a `BTreeMap<u64, SmallVec<u32, 4>>`
  (`src/grapheme/arena.rs:53`) on the interning hot path. The hash is already
  fixed-seed and deterministic (`Arena::hash`), so a `HashMap` with a fast
  hasher (or an open-addressed table) is a straight win on emoji/CJK-heavy
  frames. Benchmark `intern_dedup_hit` before and after.
- The `Cell`/`Grapheme` layout is good; don't touch it.

### 3.7 Demos, snapshots, and distribution — **M**

- Two or three flagship demos: (a) inline streaming log with scrollback, (b)
  dashboard with modal/layers/table, (c) a 60 fps stress demo (matrix rain or
  life) to prove the budget. Record GIFs and put one at the top of the README.
- `Frame` → ANSI/SVG/HTML for docs and snapshot tests. SVG gives README
  screenshots without a terminal and a golden-test format that is readable in a
  diff. `Buffer::to_string` is the plain-text half; the styled half is missing.
- Optional, high leverage: a wasm demo feeding the same encoded bytes to
  xterm.js. The encoder writes to any `Write`, so this is mostly plumbing and
  it lets people *see* the project in a browser.
- `FrameStats` (cells painted/diffed, bytes emitted, per-stage µs) behind a
  `tracing` feature. TUI debugging without this is guesswork; it is also the
  data you need to justify any optimization.

### 3.8 Platform matrix — **M**

`terminal` is Unix-shaped: `rustix`, `rustix-openpty`, `filedescriptor` and no
`cfg(windows)` in the pty/session layer, while `ansi` carries a Windows-console
capability profile that nothing consumes. Decide and document: Unix-only for
now with CI on Linux/macOS, or add ConPTY. Silently not compiling on Windows is
the worst option for a crate named as a TUI toolkit.

### 3.9 API hygiene — **S**

- `Buffer` derefs to `Vec<Cell>` and `DerefMut` exposes `push`/`pop`/`truncate`/
  `retain`, any of which desyncs `len` from `width*height` and turns the grid
  into a panic (or UB through the unchecked family). Expose `&[Cell]` and a
  checked `cells_mut()`, or at least document the invariant and hide the
  length-changing methods.
- `Renderer`/`Runtime` expose every internal field (`arena`, `buffer`,
  `presenter`,
  `encoder`, `session`). That is convenient for tests and hostile to invariants.
  A `#[doc(hidden)]` test-access trait plus accessors would keep the pipeline
  honest.
- `terminal` carries `proptest` and `serial_test` as **normal** dependencies
  (they are used only in `#[cfg(test)]` modules), so every downstream build
  compiles proptest's tree. Move to `[dev-dependencies]`; `smol` is unused.
  `serial_test` should actually be used by the session tests that race the
  global latch.
- `terminal::events` is both a module and a function; `try_` means both
  "fallible" and "non-blocking"; two `Capabilities` types. The naming notes in
  `notes/event-listener-review.md` already list the right fixes — apply them.

### 3.10 Notes that track the code — **S**

`notes/NEXT.md` now references `Layout::dirty`, `Layer::dirty`, `Layer::clip`
and `Presenter::insert_above`, none of which exist; `future.md` mixes
struck-through
resolved items with open ones. That is normal for a design record, but it costs
trust. Add a `Status: done / open / superseded` line per item (or a date and a
commit), and move actionable defects to issues. A reader should not need
`git log` to know what is real.

---

## 4. Defect and quick-win table

| Sev | Where                                                      | Issue                                                             | Fix                                                        |
|-----|------------------------------------------------------------|-------------------------------------------------------------------|------------------------------------------------------------|
| P0  | `src/buffer/buffer.rs:129-136`                             | `from_strings` can write OOB with more lines than rows (UB)       | clamp/iterate `0..height`, add regression test             |
| P0  | `src/buffer/buffer.rs:466,498`                             | safe `*_unchecked` public fns wrap unchecked access               | make them `unsafe fn` or check                             |
| P0  | `src/renderer/painter/buffer_surface.rs:50-72`             | safe `Surface` methods reach unchecked writes                     | clip/check in the impl; document the contract              |
| P0  | `src/renderer/encoder/encoder.rs:476`                      | `from_utf8_unchecked` with public `get_mut`                       | build/return bytes, or `String::from_utf8`                 |
| P0  | `src/document/layout/layout_context.rs:310,316`            | `todo!()` on taffy hoisting; hoisted absolute layouts panic       | implement, or reject `Position::Absolute` with an error    |
| P1  | `src/app/viewport.rs:142,231` + `app.rs:235`               | inline band drifts +1 per resize; clamps to band height           | one placement policy; idempotent `reanchor`; rewrite tests |
| P1  | `crates/ansi/src/decoder/core/scan.rs`                     | DCS payload never captured; streaming/batch disagree (documented) | break on `DcsData`, parse payload in `parse_dcs`           |
| P1  | `crates/terminal/src/session.rs:502,521`                   | global latch races tests; `Modes::reverse` bug                    | `serial_test`/per-fd latch; fix reverse                    |
| P1  | `crates/terminal/src/ops/fd_ops.rs`, `pty.rs`              | doctests reference private modules                                | re-export or fix paths                                     |
| P1  | `crates/utils/src/incremental.rs:11`                       | unclosed code fence                                               | close it                                                   |
| P1  | `README.md:17,35-36`, `examples/*`                         | stale paths/commands, missing `canvas.rs`                         | fix or test docs                                           |
| P2  | `Cargo.toml:45`                                            | `utils` workspace excluded from root tests                        | unify workspace                                            |
| P2  | `crates/terminal/Cargo.toml`                               | test deps in normal deps; `smol` unused                           | move/unset                                                 |
| P2  | `crates/ansi/src/core/parameters/parameterized.rs:324,343` | `panic!("")` / `todo!()` in public impls                          | remove impls or make unreachable explicit                  |
| P2  | `src/grapheme/arena.rs:53`                                 | `BTreeMap` interner                                               | hash table                                                 |
| P2  | all crates                                                 | path deps without versions; no LICENSE                            | package-ready metadata                                     |
| P2  | `src/`                                                     | `SynchronizedOutput` mode unused; color conversion unused         | wire into encoder                                          |

---

## 5. Suggested sequence

**Milestone 0 — trustworthy (week 1)**
Green tests (decide each red test: fix or delete with a reason), CI, one
workspace, LICENSE, `version` on path deps, Miri +
`deny(unsafe_op_in_unsafe_fn)`,
fix the `from_strings` UB. Publish-lint: `cargo package` passes for `ansi` and
`geometry`.

**Milestone 1 — runnable (weeks 2-3)**
`App::run` + `VirtualTerminal` + frame-on-demand + panic-safe teardown. Port one
example to a real loop. Add `FrameStats`. This is the foundation for everything
below.

**Milestone 2 — legible (weeks 4-5)**
One content model + declarative reconciliation; retire `mono`'s layout; two
flagship demos; `Frame` → SVG/ANSI snapshots; fix README with tested commands.

**Milestone 3 — capable (weeks 6-8)**
Widget layer (input/list/table/tabs/scroll); wire `terminal::Capabilities` and
color conversion + sync output; inline `FrameLog` + `BufferView` + styled
`insert_above` with the streaming demo.

**Milestone 4 — adoptable**
Stable-core feature split; publisher story for `ansi`/`geometry`; platform
matrix and CI matrix; fuzzing/conformance for the decoder.

---

## 6. What I would *not* do yet

- **Don't micro-optimize the measured stages.** 5.7 µs paint / 13 µs text
  against
  16.6 ms is not the problem. Bench the unmeasured diff/encode path first.
- **Don't add widgets before the runtime and one content model.** You will build
  them twice.
- **Don't rewrite the ANSI decoder.** It is large but coherent; fix the DCS bug,
  fuzz it, and keep the API.
- **Don't add async/futures** until a real use case demands it; the blocking
  `find`/poll model in `terminal::events` is the right default for a TUI.
- **Don't chase layers/composition before `BufferView`.** The view is the
  primitive; layers are a policy on top.
- **Don't publish 0.1 with the current inline semantics.** Freeze the anchor
  contract first; it is the one thing users will build on.
