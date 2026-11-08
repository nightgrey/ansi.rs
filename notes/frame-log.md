# Inline streaming: the frame log

Applying [Terminal Rendering: Why Inline Mode is Crazy Town][article] to
`src/app/`. The short version: the pipeline already understands half of the
article — a solved viewport, a cell diff, a bounded erase. It is missing the
other half: **an append-only frame log with a live window**.

[article]: https://raw.githubusercontent.com/tomyan/svelterm/refs/heads/main/blog-terminal-rendering.md

## 1. The rules the article actually gives

1. **Scrollback is write-once.** Nothing above the viewport origin may be
   addressed again — no `CSI 3 J`, no `CSI 2 J`, no cursor into history.
2. **Append only.** Output is a log of sections (`append(Component, props)`),
   never a tree that is re-rendered in place.
3. **Free what leaves.** A section is dropped the moment its rows pass out of
   the live area; the terminal already holds the pixels.
4. **Repaint only the live area.** Resize re-solves the live window; stale
   wrapping above it is accepted.
5. **Bounded memory.** Cost per frame is proportional to the live area, not to
   the session length.

Plus the two anti-patterns to design out: the full reset (`ED 3` + `ED 2` +
repaint) and "fighting" the viewport (cursor moves that assume the terminal is
a framebuffer). The article's table calls the target row *SvelTERM (planned):
native scrollback, live-area-only resize, bounded memory, no flicker.*

## 2. Where `src/app/` stands

| Rule                  | Today                                                                                                                      | Verdict                |
|-----------------------|----------------------------------------------------------------------------------------------------------------------------|------------------------|
| Scrollback write-once | No `ED 2`/`ED 3` anywhere in the app path; the only erase is `EraseDisplayToEnd` at the viewport origin (`encoder.rs:271`) | already right, keep it |
| Append only           | `Content` is one value, measured and painted whole (`content.rs:11`)                                                       | **missing**            |
| Free what leaves      | `Renderer`'s buffers are viewport-sized, so the *screen* is bounded; the `Content` (a `Document`) is not                   | **missing**            |
| Live-area resize      | `App::resize` re-anchors and invalidates (`app.rs:239`) — but re-reserves a full screen first                              | **partly**             |
| Bounded memory        | one content = the whole transcript                                                                                         | **missing**            |
| No flicker            | `Renderer::reconcile` erases and repaints on *any* size change (`renderer.rs:94`)                                          | **partly**             |

Four concrete defects found while reading, before any redesign. 2.1–2.3 are
fixed by Phase 0; 2.4 is still open.

### 2.1 `Inline(max)` is dead, and a test says so

`Viewport::solve` binds `max` and never uses it:

```rust
// src/app/viewport.rs:227
ViewportMode::Inline(max) => {
let anchor =...;
let width =...;
let height = self
.content
.unwrap_or( self.window)
.height
.min( self.window.height.saturating_sub(anchor.y));   // no `max`
```

`App::new` makes it worse by passing the *screen* height as the cap
(`app.rs:86`): `Viewport::inline(window, window.height, …)`, and `switch` /
`resize` pass `window.height` too (`app.rs:189`, `:250`). The cap never
reaches the solver anywhere.

```
$ cargo test -p kosmos --lib app::
...
test app::viewport::tests::inline_height_follows_content_between_zero_and_the_caps ... FAILED
  left: 80x9   right: 80x5    ("capped by the mode")
```

This matters beyond the red test: today "the band" is allowed to be the whole
screen, and content taller than the screen is *clipped*, not streamed — the
exact silent-loss failure the article is about.

### 2.2 The band pre-reserves a whole screen

`App::new` calls `Self::reserve(&mut session, cursor, 0, window.height)`, and
`reserve` computes `InlinePlacement::new(cursor, height, offset, height)`
(`app.rs:282`). With `screen == max == window.height` that is
`rows = window.height - cursor.y - 1`: it writes that many `\r\n` from the
cursor row, which scrolls the screen by `cursor.y` — pushing the *visible shell
history* into scrollback — and then inserts the same number of lines. Startup
therefore scrolls the visible history away and anchors the band at row 0,
whatever the content turns out to be. `resize` and `switch` do it again, so
every resize can scroll away another screenful.

The band should reserve **nothing** — at most one `\r\n` to start below the
prompt; it grows by painting downward and scrolls only when it reaches the
bottom (below).

### 2.3 `park_cursor` measures the wrong height

`park_cursor` uses the mode's `max_rows` (`app.rs:304`), not the solved
`viewport.height()`. With `Inline(10)` and two rows of content, the prompt is
parked eight rows below the band. It should use the solved height — or, after
the change below, the log's window bottom.

### 2.4 `RenderCommand::ClearToEnd` is dead

`ClearToEnd` is defined (`renderer.rs:193`) and encoded (`encoder.rs:171`), but
nothing ever constructs it: `Renderer::invalidate` writes the ED itself
(`encoder.rs:271`). Either delete the command or route `invalidate` through it —
two paths that must agree on "address the origin, default the background, erase
to the end" is exactly how they drift. (`tests.rs:18` claims the path is covered
by the encoder tests; it is not.)

## 3. The model

Everything follows from two coordinates:

- the **window** — the screen rows the app still manages;
- the **offset** — how many content rows are above it (frozen; still visible
  until they scroll off, never repainted).

```
 screen                         content
  0 ┌───────────────────────┐
    │ shell history         │   ← frozen, not addressed again
    │ frame 0               │   ╮  rows above `offset`
    │ frame 1               │   ╯  (may still be visible; never repainted)
  o ├───────────────────────┤   ← window origin = bottom - height
    │ frame 2               │   ╮
    │ frame 3               │   │  live: measured, painted, diffed
    │ frame 4  (tail)       │   ╯  `offset ..= total`
  b ├───────────────────────┤   ← cursor row, after the newest row
    │ (unused screen)       │
  S └───────────────────────┘
```

Two independent motions, and conflating them is what causes flicker:

- **content advances** (`offset` grows): the window describes later rows, so
  the front buffer shifts up by the advance, and no terminal byte is needed;
- **the screen scrolls** (`SU`): the whole screen moves up when the content
  reaches row `S`; the top rows freeze into scrollback.

They differ by the screen position of the window's bottom. Growth with room
below moves the window down on screen and shifts the buffer; growth at the
bottom scrolls the screen and keeps the window's screen position. Both are
just `offset`/`bottom` arithmetic — see §5.

### Invariants

- **I1** `frames` is the un-evicted suffix of everything appended. Evicted
  frames are never referenced again.
- **I2** `height = Σ frame.height ≤ budget ≤ window.height`, where
  `budget = Inline(max).min(window.height)`.
- **I3** `origin + height ≤ window.height`; the window is bottom-anchored at
  the content's end.
- **I4** A frame is entirely inside the window or entirely evicted. The window
  is frame-aligned, never cuts a frame.
- **I5** Nothing above `origin` is painted, addressed or erased.
- **I6** The *front* buffer is the screen model: growth shifts it, and the
  window never covers a row it did not paint. The back buffer is recomposed
  each frame (Phase 1) and cached from the front in Phase 2 — the `swap` in
  `Renderer::render` leaves `back` one frame behind `front`, not equal to it.

I4 is a deliberate simplification, and it is what keeps the implementation
small:

- `Painter`'s translate is `Point<u16>` (`painter.rs:137`), so a partially
  scrolled frame — which needs a *negative* origin — cannot be painted through
  it;
- `Document::paint_into` clears its whole surface (`document.rs:396`), so every
  frame must get its own clipped surface anyway.

With whole frames, a frame paints from its own row 0 into a view of exactly its
rows: no negative offsets, no per-frame scratch buffer, no copy. The price is
that eviction happens in frame-sized units; the window can come out smaller
than the budget by up to `max_frame_height - 1` rows, and those rows are simply
blank at the bottom (the next append fills them).

## 4. Types

### 4.1 `FrameLog<T>` — `src/app/frames.rs` (new)

The log is **not** a `Content`. A `Content` paints one frame; the log owns many
and only the driver can move the terminal — so `Runtime` owns the log and drives
it,
exactly as it owns the session and the viewport today. `Content` itself is
unchanged, so `Document` and `Immediate` do not move.

```rust
/// One committed section of output.
pub struct Frame<T> {
    content: T,
    height: u16,   // measured at the current window width
}

/// The live window into an append-only log.
pub struct FrameLog<T: Content> {
    frames: VecDeque<Frame<T>>, // only the live window; older frames are gone
    total: u16,                 // content rows ever appended (saturating)
    offset: u16,                // rows above the window = frozen
    budget: u16,                // live-area cap for this render
}

impl<T: Content> FrameLog<T> {
    pub fn append(&mut self, content: T, spacing: Spacing) -> Result<FrameId, AppendError>;
    pub fn tail_mut(&mut self) -> Option<&mut T>;   // the only mutable frame
    pub fn len(&self) -> usize;
    pub fn total(&self) -> u16;
    pub fn offset(&self) -> u16;
    /// Evict whole frames off the top until the window fits `budget`;
    /// returns the live size (width from the last measure).
    pub fn retain(&mut self, budget: u16) -> Size;
    /// Measure the tail — every frame, after a width change.
    pub fn measure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    pub fn remeasure(&mut self, spacing: Spacing) -> Result<Size, RenderError>;
    /// Paint the window, each frame into its own `BufferView`.
    pub fn paint(&mut self, surface: &mut BufferSurface) -> Result<(), RenderError>;
}
```

`App<T, W>` changes one field: `content: T` becomes `frames: FrameLog<T>`.
`App::new(content, …)` is `empty()` plus one `append`, so every existing caller
still works; `app.content` becomes `app.frames.tail_mut()`. A heterogeneous log
is `App<Box<dyn Content>, W>` — `Content` is object-safe, and a blanket
`impl Content for Box<T>` is all that is needed.

Two measurement edge cases the log must handle because `Content` cannot:

- `Immediate` reports `Size::MAX` (`content.rs:32`) — it paints whatever space
  it is given. Such a frame is a **fill**: it takes the whole budget, is never
  evicted, and is only valid as the sole frame. That is exactly the fullscreen
  and immediate cases (`../examples/inline.rs`), and it keeps `App::new`
  working unchanged.
- A measurable frame taller than the budget is `TooLarge` in a log (page it,
  §10), but when it is the sole frame it is simply clipped to the window —
  today's fullscreen `Document` behaviour, preserved.

`AppendError` therefore has one real case — `TooLarge`, a frame that cannot fit
the budget and needs paging (§10). A zero-row frame is dropped, not appended.

### 4.2 `BufferView` — `src/renderer/painter/buffer_view.rs` (new)

The missing primitive from `NEXT.md`. A `Surface` over a rectangle of a
`Buffer`:

```rust
pub struct BufferView<'a> {
    buffer: &'a mut Buffer,
    arena: &'a mut Arena,
    origin: Point,   // frame top-left in the live buffer
    size: Size,
}

impl Surface for BufferView<'_> {
    fn rect(&self) -> Rect { Rect::new(Point::ZERO, self.size) }  // local coords
    // fill/put/text translate by `origin` before touching the buffer
}
```

Because `rect()` is the frame's own bounds, `Painter::new` clips to the frame
and `Document::paint_into`'s `ctx.clear()` clears **only that frame**, not the
rest of the live area. `FrameLog::paint` becomes:

```rust
let mut y = 0;
for frame in & mut self .frames {
let mut view = surface.view(Rect::new(0, y, width, frame.height));
frame.content.paint(& mut view) ?;
y += frame.height;
}
```

### 4.3 `Viewport` — `src/app/viewport.rs`

Two changes:

1. `solve` honours `Inline(max)`:
   `height = min(content.height, max, window.height - anchor.y)`.
2. `budget()` — `Inline(max).min(window.height)`, the live-area cap the log is
   told each frame. `max_rows()` on `ViewportMode` gives the raw cap.

The viewport is told the log's **live height**, never the total, so it never
needs to know a log exists: `fit` keeps its contract of "the size the content
wants". The frozen boundary belongs to the log, which is the only thing that
can evict a frame.

`InlinePlacement` keeps its arithmetic but shrinks to the startup anchor: the
driver places the band's *bottom* at the cursor row with `rows = 0`. No
pre-reservation, no `InsertLine`.

### 4.4 `Renderer` — `src/renderer/renderer.rs`

Split the two meanings currently fused in `reconcile`:

```rust
/// The terminal changed: buffers must repaint from scratch.
pub fn invalidate(&mut self) -> Result<(), RenderError>;   // exists today

/// The window moved but the terminal did not: advance the screen model by the
/// frozen row count, **without** erasing. `rows` is the content advance.
pub fn shift(&mut self, rows: u16) {
    self.buffer.front.scroll_up(rows);
    self.presenter.invalidate();   // its row-hash cache is stale
}

/// Mode/size/anchor only, plus buffer resize. Invalidates on a terminal resize
/// or mode switch, never because the log grew.
pub fn sync(&mut self, viewport: &Viewport) -> Result<(), RenderError>;
```

`shift` touches only `front` (the screen model). The back buffer is recomposed
by the paint below and resized by `sync`; the `swap` in `render` leaves it a
frame behind, so starting a retained paint requires copying `front` into `back`
first (Phase 2).

`shift` must also **forget the encoder's pen**. A whole-screen scroll moves rows
under the cursor, so the encoder's belief about it no longer describes the
content; `sync` only clears it when the anchor changes, and a bottom-anchored
scroll does not. Without the clear, the next `Move` elides a necessary address.
`deposit` has the same obligation (the region-scroll path already clears it,
`encoder.rs:167`).

`Presenter` needs a public `invalidate()` that drops `ScrollDetection`'s
`hashes`; after a shift the cache describes the pre-shift `front`, and
`ScrollDetection::run`'s contract is that `prev` is the previous `next`.

Why call it at all? Because after the shift, the diff should be a pure cell
diff. If the presenter re-detected the deposit as a `Scroll`, it would emit
DECSTBM + `SU` — a *region* scroll, which per the article **discards** rows at
the region top instead of freezing them (`Scroll`, `scroll_detection.rs:14`).
Transcript
movement must never go through `RenderCommand::Scroll`.

## 5. The frame loop

State the app tracks: `bottom` (screen row after the newest content),
`painted_total`, `painted_offset`.

```rust
pub fn render(&mut self) -> Result<(), RenderError> {
    // 1. Measure the tail (every frame, after a width change) and work out
    //    where the content now ends, and whether that end pushes off-screen.
    let measured = self.frames.measure(self.viewport.spacing())?;
    let total = self.frames.total();
    let growth = total.saturating_sub(self.painted_total);   // rows appended
    let bottom = (self.bottom + growth).min(self.window.height);
    let scroll = (self.bottom + growth).saturating_sub(self.window.height);

    // 2. The window is what fits between the screen top and that end. The
    //    log evicts whole frames off the top to fit the budget; `retain`
    //    returns the height it kept, which is the viewport's content size.
    let live = self.frames.retain(self.viewport.budget().min(bottom));
    let offset = self.frames.offset();
    let shift = offset.saturating_sub(self.painted_offset); // rows frozen
    let origin = bottom - live.height;

    // 3. Terminal scroll first: it moves every row, including the ones the
    //    model no longer covers. `shift` is the *other* motion (see §3).
    if scroll > 0 {
        self.deposit(scroll)?;
    }

    self.renderer.shift(shift); // screen model advances, no erase
    self.viewport.reanchor(Point::new(0, origin));
    self.viewport.fit(live); // anchor is current, so this is the exact height
    self.renderer.sync(&self.viewport)?; // resize + anchor; no invalidation

    self.painted_total = total;
    self.painted_offset = offset;
    self.bottom = bottom;

    // 4. Paint the window and present the diff.
    {
        let mut surface =
            BufferSurface::new(&mut self.renderer.buffer.back, &mut self.renderer.arena);
        self.frames.paint(&mut surface)?;
    }
    self.renderer.render()?;
    self.viewport.commit();
    Ok(())
}
```

`deposit` is the entire "push into scrollback" primitive:

```rust
fn deposit(&mut self, rows: u16) -> Result<(), AppError> {
    // Whole-screen scroll only. A DECSTBM region scroll would *discard* the
    // rows leaving the region instead of freezing them, and the article's
    // whole point is that leaving the screen is what makes them history.
    if self.renderer.encoder.capabilities.contains(Capabilities::SU) {
        self.session.write_escape(ansi::ScrollUp(rows as usize))?;
    } else {
        // Fallback: a newline at the last row scrolls the screen by one.
        self.session
            .write_escape(CursorPosition(0, self.window.height - 1))?;
        for _ in 0..rows {
            self.session.write_all(b"\r\n")?;
        }
    }
    self.session.flush()?;
    Ok(())
}
```

Note the ordering: the terminal scroll must not go through the encoder, because
the encoder's `pen` is a *belief* about the cursor and a raw `SU` invalidates
it. After a deposit, `pen.clear()` as the scroll path already does
(`encoder.rs:167`); the next `Move` re-addresses instead of eliding.

### Growth, in one table

Let `S` be the screen height, `H` the window height, `b` its bottom row, `g`
the rows appended this frame.

| Situation         | Terminal                           | Window                      | Buffer                          |
|-------------------|------------------------------------|-----------------------------|---------------------------------|
| `b + g ≤ S`       | nothing                            | `b += g`, `origin = b - H`  | shift up `shift`, resize to `H` |
| `b + g > S`       | whole-screen `SU` by `g - (S - b)` | `b = S`, `origin = S - H`   | same shift, same resize         |
| eviction (always) | —                                  | `H` shrinks by whole frames | shift up by the evicted rows    |

Worked example, `S = 24`, `budget = 10`, four-row frames, band bottom `b = 6`:
`T = 4, offset = 0, H = 4, origin = 2`. Append 8 rows: `T = 12`, frames
`3 × 4` don't fit in 10, so one frame is evicted → `offset = 4, H = 8`;
`growth = 8`, `shift = 4`, `b = 14`, `origin = 6`, no scroll. The frozen frame
is still on screen at rows 2..6 and is never touched again; the window is
`6..14`, the front buffer drops its top 4 rows and grows to 8. Rows 2..6 are
history from this point on, even before they physically leave the screen.

## 6. Resize

The article's answer is: relayout the live area, accept staleness above it.

```rust
pub fn resize(&mut self, terminal: Size) -> Result<(), AppError> {
    // The terminal reflowed everything, including scrollback we will never
    // repaint. Ask where the end of our output actually is now; this is why
    // the cursor is parked at the append point after every present, not only
    // on drop.
    let cursor = self.session.try_cursor_position()?;
    self.window = terminal;
    self.bottom = cursor.y;

    // Re-measure every live frame at the new width: heights change, so the
    // window does too. Frames that no longer fit are evicted, exactly as
    // growth evicts them.
    self.viewport.resize(terminal);
    let _ = self.frames.remeasure(self.viewport.spacing())?;
    let live = self.frames.retain(self.viewport.budget().min(self.bottom));
    let origin = self.bottom - live.height;

    self.viewport.reanchor(Point::new(0, origin));
    self.viewport.fit(live);

    // One erase, bounded below the new origin — nothing above it.
    self.renderer.invalidate()?;
    self.painted_total = self.frames.total();
    self.painted_offset = self.frames.offset();
    Ok(())
}
```

This is the only remaining `ED` in the app path, and it is bounded to
`[origin, S)`. It is what `Renderer::invalidate` already does. There is no
`CSI 2 J`, no `CSI 3 J`, no full re-render of history, and therefore none of
Claude Code's flash.

Two cases the resize path still has to decide (both are policy, not
mechanism):

- **shrink.** `H` may exceed the new screen, or a frame may no longer fit the
  new budget. Evict from the top until it does, exactly as growth does; the
  frames that were on screen above the window are gone to scrollback (for
  terminals that reflow) or lost (for those that truncate) — either way, never
  our business again.
- **grow.** There is more room. The window can show more frames, but the ones
  already frozen are *not* recoverable — nothing pulls them back out of
  scrollback. Grow the window with the frames we still hold; do not try to
  resurrect the rest.

## 7. Escape contract

Enforce it in code review and in the test oracle:

| Allowed for transcript motion                                    | Forbidden                                                   |
|------------------------------------------------------------------|-------------------------------------------------------------|
| `SU` with **no** margins (whole screen), or `\n` at the last row | `SU`/`SD` inside a `DECSTBM` region for transcript movement |
| `CUP` inside `[origin, S)`                                       | `CUP`/`CUU` above `origin`                                  |
| `ED 0` at `origin` (bounded)                                     | `ED 2`, `ED 3`                                              |
| `IL`/`DL` inside the window                                      | `IL`/`DL` above `origin`                                    |
| `SGR`, `CUP`, `CUF/CUB` inside the window                        | any sequence that assumes scrollback is readable            |

## 8. Tests

1. **Unbreak the cap.** `ViewportMode::Inline(max)` in `solve`; `App::new`,
   `switch`, `resize` all stop passing `window.height`. The existing failing
   test becomes the cap's contract.
2. **Extend the oracle.** `src/renderer/tests.rs` already models the terminal
   (grid, margins, ED, SU/SD, phantom wrap). Add a `scrollback: Vec<Vec<Cell>>`
   that receives rows pushed off row 0, and assert after every frame:
    - the scrollback prefix never changes (append-only), and
    - no `3 J`/`2 J` appears, and
    - the live window equals the model's window cell for cell.
3. **Byte-level sequences.** A `Vec<u8>` writer (`App::new(…, Cursor<Vec<u8>>)`
   already works): append 5 frames of 4 rows into a 24-row terminal and assert
   the byte stream contains one `SU` per overflow, no `ED`, and `origin`
   arithmetic in the `CUP`s.
4. **Eviction is observable.** A frame with a `Drop`-counter content: append
   past the budget, assert exactly the frames above the window were dropped.
5. **Resize accepts staleness.** Resize after freeze; assert the bytes touch no
   row above the new origin, and that the live rows are correct at the new
   width.
6. **Property test.** Random `append`/`resize`/`render` sequences against the
   oracle: the scrollback is a prefix-consistent, monotonically growing log and
   every visible cell is right.

## 9. Phases

**Phase 0 — geometry truth (done).**
`viewport.rs`: `solve` honours `max`; `budget()` added. `runtime`: the cap is
`Inline(max_rows)` in `new`; `reserve` is replaced by `anchor`, which writes at
most one `\r\n` and lands the band on the row below the cursor (no
`InsertLine`); `resize` keeps the band's top, clamps it into the new window, and
writes nothing; `park_cursor` uses the solved height. `switch` also re-anchors
through `Renderer::reconcile` before invalidating, so leaving the alternate
screen erases from the band origin down instead of wiping the main screen from
row 0. Tests: the cap contract
(`an_unmeasured_inline_band_takes_the_cap_not_the_screen`), `budget`, and
`anchor_row`.

**Phase 1 — the log.**
New `src/app/frames.rs` (`Frame`, `FrameLog`, `AppendError`),
`src/renderer/painter/buffer_view.rs`, `Runtime`'s `content` field becomes
`frames: FrameLog<T>` (`new` = empty + `append`), `App::append`/`render` per §5,
`deposit`, `Renderer::shift`, `Renderer::sync`, `Presenter::invalidate`.
Result: streaming output with native scrollback, bounded live memory, no erase
on growth.

**Phase 2 — retained composition.**
Copy `front` into `back` at the head of the paint (the `swap` leaves `back` one
frame behind), then only paint frames whose content changed; the copied rows are
already correct, so an untouched frame costs nothing and emits nothing. This is
the moment `Layout::dirty` / `Layer::dirty` (`NEXT.md`, "decide it, don't
maintain it") start paying: a `Frame::dirty` bit lets `paint` skip the frame's
tree walk entirely. Measured height is cached per frame, so a committed frame
costs nothing until it is evicted.

**Phase 3 — the awkward cases.**
Tall frames (§10), shrink policy, the pump when pending rows exceed the window,
and a `frames` example under `examples/`.

## 10. Open questions

- **A frame taller than the budget.** `FrameLog::append` can reject it
  (`TooLarge`) and the caller pages it, or the log can page it itself by
  painting a window of the same frame across successive renders. The second is
  the honest one for an LLM message; it needs the frame's content to paint a
  row range, which is the same `BufferView` idea one level down (a view into
  the *content*, not the buffer). Keep `TooLarge` until that exists.
- **Pending rows.** `append` is cheap; `render` presents one window. If more
  than a window of rows is queued, `render` must either pump until caught up or
  expose `pending()` and let the caller loop. Do not drop.
- **Shrink is lossy.** On a shorter terminal, live frames above the new window
  are frozen. That is the article's accepted trade-off, but it means `FrameLog`
  should expose what it froze (`frozen()`) so an app can log or react.
- **`Fixed` mode.** It is an overlay on the alternate screen and has no
  scrollback to preserve; `FrameLog` is `Inline`-only. `Fullscreen` could use
  it for virtual scrolling (Gemini CLI's trade-off), but that is a different
  feature and should not be smuggled in here.
- **The prompt row.** `InlinePlacement` with `offset = 0` puts the band's top on
  the cursor's row, which is where the shell left the prompt — so the first
  paint overwrites it. Anchor one row lower (write a single `\r\n` before the
  first frame, or have the caller pass `cursor.y + 1`). Decide once, in
  `InlinePlacement`, not per example.
- **`Arena` never shrinks.** It dedupes interned clusters, so a long session is
  bounded by distinct graphemes rather than by output length — fine in
  practice, worth a measurement before trusting it.

## 11. What not to do

- Do not clear scrollback to "fix" a stale frame. `ED 2`/`ED 3` are how Claude
  Code got its flash; the app has never needed them and must not start.
- Do not repaint above `origin` after a resize. The rows are either frozen
  (already correct) or gone (in scrollback); either way they are read-only.
- Do not use `RenderCommand::Scroll` for output growth. It is a DECSTBM
  region scroll and discards the rows that leave the region; keep it for
  changes *within* the window.
    - Do not reserve rows the content has not produced. The band grows by
      painting
      downward and scrolls at the bottom; reservation is what makes the terminal
      jump.
