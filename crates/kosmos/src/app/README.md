# Draft

## 0. Who you're working with

Nico: Rust and TypeScript, terminals/TUIs, graphics, systems programming. Prefers
functional, composable, fast primitives over frameworks (`@thi.ng/umbrella` is the
reference point). Explicitly asked for: *"I don't know" is a valid answer*, and *flag XY
problems when you see them*.

Practically, this session went well because it was **opinionated and specific** — naming
a concrete failure mode rather than listing options, and disagreeing where disagreement
was warranted. Nico pushed back twice and was right both times; one of those reversals
(§6) improved the design materially. Don't flatten into agreement.

---

## 1. The organizing idea

> **Mode is policy. Geometry is the solved result.**

Every stage reads the same solved geometry. Only **one** function contains `match mode`
for layout. `resize` and `fit` aren't different operations — they're two *inputs* to the
same solver:

| Verb | Meaning | Source |
|---|---|---|
| `resize(Size)` | **exogenous** constraint | SIGWINCH — the terminal changed |
| `fit(Size)` | **endogenous** constraint | content measured itself |

Both write a field, both re-solve, both return `bool` (changed). Both verbs appear at
every layer with **identical semantics**. That's the consistency test: *if a verb means
something different one layer down, it's the wrong name.*

There is one honest exception (§9): `Mode` branches a second time in the Encoder, for
absolute vs. relative addressing. That branch is real and should be named, not hidden.

### The companion axiom

> **Intent flows down. Facts flow up. They never share a type.**

Three size-shaped types exist and each has exactly one direction:

| Type | Is | Direction | Can be indefinite? |
|---|---|---|---|
| `Dimensions` = `Size<Length>` | what an element **asks for** | down | yes (`Auto`, `Percent`) |
| `Space` = `Space` | what a parent **offers** | down | yes (`Min`, `Max`) |
| `Size` = `Size<u16>` | what something **measured** | up | **no** |

`measure(space: Space) -> Size` is the entire seam, and its asymmetry is the point:
possibly-indefinite in, definitely-definite out. §10 has the failure mode from getting
this wrong, which is worth reading before touching any of it — it was a real regression,
not a hypothetical.

---

## 2. Geometric primitives

**Status: implemented and tested** — in the **`geometry` crate**, not in this
module. (`next/geometry.rs` is the §4 solver; the appendix listing below is
the original stand-in file, kept for its rationale and its tests.)

The crate is shared between the CSS-inspired style layer and the render pipeline. Three
value domains exist and only two belong together:

| Domain | Scalar | `Auto`/`Percent`? | Consumers |
|---|---|---|---|
| Style intent | `Length`, `Available` | yes | user API, taffy |
| Layout output | `f32` | no | taffy internals |
| Device | `u16` cells | **no** | Renderer, Presenter, Encoder |

Containers are shared across all three (that's what the generic is for). The pipeline
must be **unable to represent** `Length::Auto`. This is enforced by a `Scalar` trait:

```rust
pub trait Scalar: Copy + Ord + Sized {
    const ZERO: Self;
    fn sat_add(self, rhs: Self) -> Self;
    fn sat_sub(self, rhs: Self) -> Self;
}
```

`Bounds<Length>` is *representable* but has no methods, because `Length` isn't `Ord` and
can't be. The style/device split is structural, not conventional.

### Types

```rust
pub struct Point<T = u16>  { pub x: T, pub y: T }        // no Ord — see below
pub struct Size<T = u16>   { pub width: T, pub height: T }
pub struct Edges<T = u16>  { top, right, bottom, left }
pub struct Sides<T = u16>  { horizontal, vertical }

pub struct Bounds<T = u16> { pub origin: Point<T>, pub size: Size<T> }
pub struct Rect<T = u16>   { min: Point<T>, max: Point<T> }   // private, max EXCLUSIVE

pub type Delta = Point<i16>;   // scroll offsets, anchor drift, damage translation
```

All parameterized on the **scalar**, never on a composite. `Rect<Point>` was tried and
rejected: it breaks unification (`fn inset<T>(Bounds<T>, Edges<T>)` can't be written when
one type's `T` is a point and another's is a scalar), and it makes `Delta = Point<i16>`
inexpressible.

Field names are `x`/`y`/`width`/`height`, not `col`/`row`/`cols`/`rows`. The geometry
crate is shared with the style layer where the neutral CSS names are correct. If terminal
vocabulary is wanted, it belongs in a render-crate alias, not in the shared primitives.

`Point` deliberately does **not** derive `Ord` — a lexicographic ordering on a 2-tuple
would be silently wrong everywhere componentwise was meant. Use `component_min` /
`component_max`.

---

## 3. `Bounds` vs `Rect` — two algebras, both needed

**Status: implemented and tested.**

An earlier draft argued for a single box type. That was wrong. They're not two
representations of one thing:

| Operation | `Bounds` (origin+size) | `Rect` (min+max) |
|---|---|---|
| translate | 1 op, size exact | 2 ops |
| resize / allocate | direct | derive |
| intersect / union | derive | 1 op |
| contains | derive | direct |

> **`Bounds` is the storage type. `Rect` is the computed type.**
> Derive a `Rect` for a clip/damage operation, use it, drop it. Don't persist it.

### The three invariants

1. **`max` is exclusive.** `Rect { min: p, max: p }` is empty, not one cell. Every
off-by-one for the next year traces back to this being ambiguous.

2. **`Rect` is always normalized; fields are private.** Every constructor runs
`component_min`/`component_max`, so an inverted `Rect` cannot exist and `size()` is
*total* rather than "total if you didn't do something silly." `intersect` returns
`Option` — `None` on disjoint **and** on empty. Without this, disjoint rects produce
`max < min`, the subtraction in `size()` wraps to ~65k, and you get a 65,000-column
clip rect and a buffer index panic three layers from the cause.

3. **Saturating translate is wrong on `Rect`.** Near `u16::MAX`, `min` moves but `max`
clamps — the rect silently shrinks. `Bounds::translate` touches `origin` only, so
`size` is preserved by construction. *This is the reason for the storage/computed
split*, and it's asserted in `bounds_translate_preserves_size_at_the_edge`, which
checks both halves: that `Bounds` survives and that the naive min/max version doesn't.
If someone flips the storage type later, that test fails and explains why.

### Consequences elsewhere

- `Layer { bounds: Bounds }`, `Geometry { viewport: Bounds }` — storage.
- `Surface { clip: Rect }` — per-frame, intersection-heavy, never stored.
- `Change::ORIGIN` vs `Change::EXTENT` (§5) maps directly onto `viewport.origin` vs
`viewport.size`. **This only works because storage is origin+size.** With min/max, an
anchor shift dirties both fields and you can't distinguish drift from a resize.
- Canvas `save`/`clip`/`restore` is the clean `Rect` case: push, intersect, `None` → skip
drawing entirely.
- `union` treats empty as identity, so a damage set folds from `Rect::default()` with no
special-casing. Combined with `intersect` never yielding empty, `PaintSurface` and
`compose()` need no emptiness checks at all.

**Suggested visibility:** export `Bounds`, keep `Rect` `pub(crate)`. One type in the
user-facing API, exclusive-max never leaks, internal representation stays free to change.
*Not yet decided.*

---

## 4. `Mode` and the solver

**Status: implemented and tested** — see `screen.rs` (`Screen`), with three
divergences from the sketch below: the exogenous field is `window` (mode-neutral,
and it reads as the thing it is), `Mode::Inline`'s cap field is `max`, and
`scroll` is **not** implemented — see §12.

`content` is a **`Size`, not `Dimensions`** — a measurement is a fact. `Auto` here
would mean "unmeasured" and `Percent` "a fraction of the constraint I was just
handed"; the solver can use neither. The inline arm is
`content.height.min(max).min(window.height)` on the height and `window.width` on
the width: a band spans the terminal and shrink-wraps only vertically.

```rust
pub enum Mode {
    Fullscreen,
    Inline { max_rows: u16 },   // named field: it's a CAP, not a height
}

pub struct Geometry {
    pub mode: Mode,
    pub terminal: Size,     // exogenous, from resize
    pub content: Size,      // endogenous, from measure
    pub scroll: Point,      // offset into content
    pub viewport: Bounds,   // ← SOLVED. never set directly
}

impl Geometry {
    pub fn resize(&mut self, terminal: Size) -> bool { …; self.solve() }
    pub fn fit(&mut self, content: Size)    -> bool { …; self.solve() }
    pub fn set_mode(&mut self, mode: Mode)  -> bool { …; self.solve() }

    fn solve(&mut self) -> bool {
        let next = match self.mode {
            Mode::Fullscreen => Bounds::from_size(self.terminal),
            Mode::Inline { max_rows } => Bounds::new(
                self.viewport.origin,          // anchored where we started
                Size::new(
                    self.terminal.width,
                    self.content.height.min(max_rows).min(self.terminal.height),
                ),
            ),
        };
        std::mem::replace(&mut self.viewport, next) != next
    }
}
```

`content` is a `Size`, not a `Bounds`. It's an intrinsic size; the positional part is
`scroll`. Conflating them means being unsure what `content.origin` means at 2am.

---

## 5. State ownership — `Delta`, `GeometryChange`, and the death of `last_*`

**Status: implemented and tested** — `delta` (`Delta`) and `screen.rs`
(`GeometryChange`). Flag names follow the field names: `Mode`, `External`, `Internal`,
`Extent`, `Origin`. `Scroll` is absent along with the field. The
`Origin`-dirty / `Extent`-clean case is pinned by
`change_separates_extent_from_origin`.

### Rule

> **Desired state flows down. Front state lives downstream.**

- **Geometry is desired state.** Re-derived every frame. Mirroring it into four structs
means four things to keep in sync — don't. Pass `&Geometry` per frame.
- **Front state is what we believe the terminal currently shows.** Presenter's `front`
buffer, Encoder's cursor/style/anchor. These *must* persist, and they aren't geometry.

So: **exactly one `Tracked<Geometry>`, in `App`.** Everything downstream is a
pure-ish function of `(&Geometry, Change, input)` plus its own front state.

### `Tracked<T>`

Don't prefix with `last_` — wrap:

```rust
pub struct Tracked<T> { prev: T, curr: T }

impl<T: Clone + PartialEq> Tracked<T> {
    pub fn get(&self) -> &T;
    pub fn set(&mut self, v: T) -> bool;
    pub fn edit(&mut self) -> &mut T;
    pub fn changed(&self) -> bool;
    pub fn delta(&self) -> Option<(&T, &T)>;
    pub fn commit(&mut self);
}
```

For buffers specifically, use the double-buffer words — **`front`** (what the terminal
shows) and **`back`** (what we're building) — so `last_` appears nowhere in the codebase.

### `GeometryChange` flags

`changed() -> bool` is too coarse. The useful question is *which part*, because each part
maps to a different downstream action:

```rust
bitflags! {
    pub struct Change: u8 {
        const MODE     = 1 << 0;
        const TERMINAL = 1 << 1;
        const EXTENT   = 1 << 2;  // viewport.size
        const ORIGIN   = 1 << 3;  // viewport.origin — inline anchor drift
        const SCROLL   = 1 << 4;
        const CONTENT  = 1 << 5;
    }
}
```

| Flag | Consequence |
|---|---|
| `MODE` | Encoder enters/exits alt-screen; Presenter drops `front` entirely |
| `TERMINAL` | reflow; usually implies `EXTENT` |
| `EXTENT` | Presenter reallocates `front`; full redraw |
| `ORIGIN` | Encoder re-anchors — **often no redraw at all** |
| `SCROLL` | Presenter may emit `Scroll { rows }` instead of rewriting rows |
| `CONTENT` | normal diff |

**`ORIGIN` is what pays for the whole scheme.** In inline mode, when the terminal scrolls
your band up, the content moved *with* it — the cells are still correct, only the anchor
is stale. `EXTENT`-clean + `ORIGIN`-dirty means "update the anchor, emit nothing."
Collapsing this into a single `bool` costs a full repaint on every scroll.

---

## 6. The four stages

**Status: implemented** — `app.rs`, `renderer.rs`, `presenter.rs`,
`encoder.rs`. Two structural divergences from the sketch below:

1. The **double buffer lives in the Renderer**, not the Presenter. The
   Presenter keeps no buffer of its own, only its command scratch and the
   scroll detector's row-hash cache — but `present` does take
   `front: &mut Buffer`, because a detected scroll has to be *applied* to the
   screen model as well as emitted, or the diff repaints every row it moved.
2. There are **two** command types, not one. `RenderCommand` is the display list
   content produces (`Style`/`Put`/`Fill`), rasterized into `back`;
   `RenderCommand` is what the diff produces for the wire. A single shared
   enum forced a `_ => {}` into the encoder that silently dropped half of it.

`RenderCommand` carries `Move`/`Style`/`Grapheme`/`Scroll` plus IL/DL/ICH/DCH;
the remaining byte minimizers (EL, ECH, REP, ED) are the old pipeline's and have
not been ported. The enum is shaped so they are added variants, not a redesign.

```
Program ──► Renderer ──► Presenter ──► Encoder ──► tty
control     compose       diff         bytes
```

```rust
pub struct Program<C> {
    geometry: Tracked<Geometry>,   // the only Tracked in the system
    renderer: Renderer<C>,
    presenter: Presenter,
    encoder: Encoder<W>,
    rx: Receiver<program::Command>,
}

pub struct Renderer<C> { layers: Vec<Layer<C>>, back: Buffer }    // no geometry field
pub struct Presenter   { front: Buffer, cursor: CursorState }     // no geometry field
pub struct Encoder<W>  { out: W, caps: Caps, term: TermState }    // no geometry field

pub struct TermState {
    cursor: Point,
    style: Style,
    anchor: Point,
    addressing: Addressing,
}
```

Naming `TermState` separately from `Screen` is worth it: **one is intent, the other is
belief, and they're wrong in different ways.**

### The split that matters

> **Presenter minimizes cells. Encoder minimizes bytes.**

Presenter has no idea escape codes exist. Encoder has no idea what changed. That
defines the whole contract between them:

```rust
pub enum DrawCommand {
    MoveTo(Point),
    Write { span: Span, style: StyleId },
    ClearRow { from: Point },
    Scroll { rows: i16 },
    Cursor(CursorState),
}
```

Presenter emits `style` per span; Encoder tracks current SGR and emits only the diff.
Neither needs the other's optimization.

### Frame loop

```rust
fn frame(&mut self) -> io::Result<()> {
    let g = self.geometry.get();
    let measured = self.renderer.compose(g);   // -> Size, layer damage unioned
    self.geometry.edit().fit(measured);        // may re-solve viewport

    let g = self.geometry.get();
    let change = self.geometry.change();

    let list = self.presenter.present(g, change, &self.renderer.back);
    self.encoder.encode(g, change, &list)?;
    self.encoder.flush()?;

    self.geometry.commit();                    // exactly one commit site
    Ok(())
}
```

`compose` → `fit` → re-read *is* the inline feedback loop. `solve()` is idempotent and
monotone here (content only shrinks against caps), so it settles in one pass — worth a
debug assert rather than a comment.

**Don't make `commit` implicit via a `Drop` guard.** It fires on the error path too, and
"we told the terminal something we didn't" is the worst class of bug in this codebase.

### Control

Consistent suffix, module-scoped:

```rust
pub mod program {
    pub enum Command { Resize(Size), Fit, SetMode(Mode), Redraw, Suspend, Resume, Quit }
    #[derive(Clone)] pub struct Control(Sender<Command>);
}
pub mod renderer {
    pub enum Command { Resize(Size), Fit, Layer(LayerId, LayerCommand), Invalidate(Rect) }
}
```

`Resize`/`Fit` appear in both with identical meaning. See §1.

### Verb table

| Verb | Where |
|---|---|
| `resize(Size)` | Program, Renderer, Presenter, Encoder |
| `fit(Size)` | Program, Renderer, Presenter, Encoder |
| `measure(avail) -> Measure` | Content only |
| `paint(&mut Surface)` | Content → layer buffer |
| `compose()` | Renderer: layers → `back` |
| `present(&back) -> DrawList` | Presenter: diff |
| `encode(&DrawList)` | Encoder: bytes |
| `flush()` | Encoder only |
| `invalidate(Rect)` / `commit()` | any stage holding `Delta` |

---

## 7. Layers

**Status: implemented, minus buffers and blending** — `layer.rs`.

Layers paint **directly into the back buffer** through a translated and
clipped `BufferDrawingContext`, rather than owning a retained `bounds`-sized
buffer of their own. That keeps compositing to "clip and draw" and costs
nothing today; per-layer retained buffers are what buy skipping clean layers,
and they are the natural next step. `Blend` is not implemented (one variant
carries no information yet); `LayerId` is a `Vec` index.

```rust
pub struct Layer<D: Draw> {
    pub sizing: Sizing,     // authored intent, per axis
    pub position: Point,
    pub z: i16,
    pub visible: bool,
    pub content: D,
}
```

**A layer stores no facts.** Every field is authored; nothing measured is kept. That is
the type's whole shape, and §7.2 is the record of arriving at it the long way.

### 7.1 `Sizing` is dead — `Dimensions` already said it

`enum Sizing { Intrinsic, Fixed(Size), Fill }` was **three new names for
`Length::Auto`, `Length::Value(n)` and `Length::Percent(1.0)`**. A layer's size is
authored intent, so it should be spelled in the vocabulary the style layer already
uses on an element. Cut it. Two things fall out for free:

- **Per-axis sizing.** `Sizing` was whole-box, so `width: 100%; height: auto` — the
  single most common terminal layout there is — was inexpressible. `Dimensions` is
  two `Length`s, so it's just `Dimensions::new(Length::FULL, Length::Auto)`.
- **One default, correct in both modes.** `Layer::new` is `Dimensions::FULL`
  (`Percent(1.0)` on both axes), and *a percentage of an indefinite axis falls back
  to auto*. Fullscreen offers a definite height, so the layer fills it; inline offers
  an indefinite one, so the layer shrink-wraps and its measurement is what sizes the
  band. **The layer never learns which mode it is in** — the mode branch stays in
  `Geometry::space`, exactly where §1 says it lives.

That last property is the one to protect. It's why `resolve` takes a `Space` and not
a `Size`: with a plain `Size` basis, `Percent(1.0)` always means "the whole window",
inline can never shrink-wrap, and you're back to a mode branch per layer.

### 7.2 The layer stores no facts

This went through three revisions and the third is the one to keep.

1. `self.size = self.content.measure(space)?` — the measurement **overwrote** the
   intent, so the layer went definite after one frame and never shrink-wrapped to
   grown content again.
2. `intrinsic: Size` stored **beside** `size` — intent preserved, and it looked
   right. Two things were wrong with it anyway:
   - **It made `&self` accessors depend on when they were called.** `bounds()`
     returned a different box depending on whether a measure pass had run this
     frame, and nothing in the signature said so. The renderer already carried the
     workaround: a comment on `compose` warning that the second measure had to be
     `content.measure`, never `Layer::measure`, or a shrink-wrapping layer would
     ratchet down to last frame's band. *A rule you can only state as a comment is
     a design defect, not a caveat.*
   - **It was a second cache in front of one that already exists.** `Document` has
     taffy's per-subtree cache keyed by the constraint, plus `mark_dirty` on every
     geometry-affecting mutation. Only the content knows which node changed, so
     only the content can invalidate — an outer cache can only get this wrong, and
     its failure mode is "hit while the tree underneath is dirty".
3. **The measurement is a parameter, not a field.** Whoever needs a resolved box
   measures and passes the result in. The layer contributes three pure functions:

   | | |
   |---|---|
   | `offer(space) -> Spacing` | narrow the offered space by the authored intent — what the content is measured under |
   | `resolve(space, content) -> Size` | intent + measurement → the layer's box |
   | `place(viewport, size) -> Bounds` | put that box at `position`, clipped |

   plus `probe(space)`, which is those three composed for the fit pass and the only
   one taking `&mut self` — because `Draw::measure` does, not because anything is
   written.

`offer` is where the interesting property lives. **A layer narrows a constraint; it
never invents one.** An axis placement decided becomes definite, so the content lays
out inside it; an axis the content decides passes through untouched and indefinite, so
the content shrink-wraps. No third case, so no mode branch — and no new type in either
direction: `offer` is `Space → Space`, `resolve` is `Size → Size`. Nothing
content-shaped ever travels upward wearing a `Length`, which is exactly what §10
exists to prevent. Returning a partially-resolved `Sizing<Dimension>` from `resolve`
was considered and is that same regression: the type would say "authored intent" while
the value meant "not known yet", and `Space` already *is* the type for that.

Falls out of this, unasked for:

- **A fullscreen frame measures its content once**, in `compose`. The probe resolves
  `Percent(1.0)` against a definite viewport by arithmetic and never asks. Inline
  still measures twice on the axis the content shapes — once to learn the height,
  once inside the band it produced — which is a genuinely different constraint and so
  a genuine second pass, not a redundant one.
- **`compose` no longer re-measures at the box.** `offer` is definite exactly where
  the layer is definite, so the content was already laid out at the box `resolve`
  returns. The warning comment went with it.
- **Percentages resolve against the offer, not the room left at `position`.** A layer
  is the size it laid its content out at, and `place` merely clips: sliding an
  overlay off the edge crops it rather than reflowing it.

Pinned by `a_probe_leaves_nothing_behind`, `placement_sized_layers_never_ask_the_content`
(a call counter, not an inference from the returned size) and
`a_percentage_resolves_against_the_offer_not_the_room_left`.

### 7.3 `Dimension::resolve` had two wrong answers

Straightening the layer surfaced both, each fixed by making `None` mean one thing:

- `Value(n)` resolved to `None` against an **indefinite** offer — so a layer pinned to
  a fixed height handed itself back to its content to size, which inline is every
  layer with a fixed height. A definite length does not need a basis.
- `Auto` resolved to `Some(0)` against an indefinite offer and `None` against a
  definite one — backwards on both, and it made `None` mean "auto, sometimes".

`None` now means exactly **"the content decides this axis"**, which is why
`needs_content(space)` is defined as `resolve(space).is_none()` rather than
re-deriving the same three cases — two functions that must agree, written once. An
overflowing percentage saturates instead of returning `None`, so arithmetic failure
can never masquerade as authored intent.

```rust
pub enum Blend { Replace, Over, BgInherit }   // not implemented
```

**Buffers are `bounds`-sized, not viewport-sized** *(agreed)*. A 3-row status bar on a
200×60 terminal shouldn't allocate 12,000 cells. Compositing becomes a clipped blit,
which is also faster.

**Buffers are retained across frames.** This is what lets `Document` skip clean subtrees:
unpainted cells keep last frame's values.

**On `Blend`:** cells don't currently alpha-blend, so today the enum is only about clean
layering (modals, overlays). `BgInherit` — take fg from this layer, bg from below — is
the one people actually want for dimming; name it explicitly rather than letting `Over`
accumulate special cases. *Nico notes cells will eventually carry alpha; revisit then.*

**Heterogeneous layers:** prefer an enum over `Box<dyn Content>` while the variant count
is small. Two variants don't justify a vtable, and the exhaustive match is genuinely nice
in the compositor.

```rust
pub enum Node<X = Never> { Document(Document), Canvas(Canvas), Custom(X) }
```

---

## 8. The Content boundary

**Status: implemented as `RenderSource`** — `draw.rs`. It is now the *only* content
trait: a second one, `Draw` ("hand me a command slice"), existed alongside it
with a per-content adapter, and the two collapsed once `paint` started returning
commands rather than writing cells.

```rust
pub trait Draw {
    fn measure(&mut self, space: Spacing) -> Result<Size, RenderError>;
    fn paint(&mut self, viewport: Rect) -> impl Iterator<Item = DrawCommand> + '_;
}
```

`paint` is **infallible**: commands are data, and a description cannot fail.
Returning an iterator rather than a `Vec` keeps allocation *policy* out of the
seam — `Document` records into a buffer it reuses across frames (`clear()`, not
drop, so steady state allocates nothing) and could become a lazy walk over
`tree.traverse()` without the signature changing; `Canvas` and user closures are
push-shaped by nature and will always want the buffer, which is why it lives on
the implementor.

`paint` takes no arena. Extended (multi-codepoint) clusters arise only from
text, so the recorder raises `DrawingContextError::RequiresArena` rather than
storing one; threading an arena through is the text engine's business.

The signature *is* the seam: `Space` in (possibly indefinite), `Size` in cells out
(never). Authored intent lives on the `LayerId` that places the content, never in what
the content answers with — see §10 for what happens when `measure` is allowed to
return `Dimensions` instead.

Three decisions differ from the sketch and are worth knowing:

- **No `Measure::Unknown`.** `Layer.size` already answers "does this layer's size
  come from its content" — and answers it *per axis*, which a whole-box variant
  couldn't. A layer that never asks its content never needs a variant meaning
  "didn't ask".
- **`measure` is also the layout pass**, so `compose` calls it on every visible
  layer — content with no layout has nothing to paint. It measures under
  `Layer::offer`, which is definite exactly where the layer is definite, so the
  content ends up laid out at the box `Layer::resolve` returns and there is no
  second box-constrained call to get wrong.
- **Caching is the implementer's job and nothing above `RenderSource` keeps a copy.**
  The contract is one sentence — *`measure` is idempotent for a given space and
  unchanged content; calling it twice is a cache hit, not a second layout* — and
  it is a contract rather than a mechanism because only the implementer can
  honour it (see §7.2). An implementer that ignores it pays in its own CPU and
  stays correct, which is the right place for that cost to land.
- **`paint` takes the concrete `BufferDrawingContext`, not `PaintSurface`.**
  `PaintSurface` as specced below is not built; the existing drawing context
  already owns clipping, and it is what the current `Document` paints into.
  Automatic damage recording is the piece that is missing — see §12.

The probe runs in **every** mode, not only inline. Only inline feeds the result into
the viewport, but it is what keeps `Geometry::content` honest (and `Change::Internal`
usable) in both, and gating it on the mode would be a third place that branches on
policy. It is close to free where it does not pay: a layer answers by arithmetic
wherever its sizing is definite, so a fullscreen probe measures nothing at all.

`measure` is *exactly* the input to `Geometry::fit`. That's the whole reason inline mode
composes.

### Two design decisions worth preserving

**1. `paint` must not report damage — `PaintSurface` records it.**

Content that under-reports damage produces artifacts you'll debug for a week. Content
*can't* under-report if the target counts the writes:

```rust
pub struct Surface<'a> {
    cells: &'a mut [Cell],
    size: Size,
    clip: Rect,
    damage: RowSpans,   // accumulated automatically per write
}

impl Surface<'_> {
    pub fn set(&mut self, p: Point, c: Cell);   // clips + records
    pub fn fill(&mut self, r: Rect, c: Cell);
    pub fn blit(&mut self, at: Point, src: &Buffer);
    pub fn damage(&self) -> &RowSpans;
}
```

> **Invariant: damage may over-report, never under-report.**

Over-reporting costs a few wasted cell comparisons in the Presenter, which finds no
difference and emits nothing. The `front` diff is the backstop, so damage is a *hint*,
not a contract — strictly safer.

**2. Sizing is resolved at the Layer, per axis.**

Sizing is a *placement* concern, not a content concern. The probe asks its content only
where resolution needs an answer — `Dimension::needs_content(space)` — and a layer
definite on both axes never asks at all. This is what dissolves the "Canvas can't
measure before it paints" problem: it stops being a special case and becomes an
ordinary sizing choice. Note `measure` does **not** get a "don't know" reply channel;
the earlier `Measure::Unknown` sketch was a second, whole-box way of saying what
`Layer.size` says per axis.

### Document vs Canvas

**`Document` is `Content`. `Canvas` is not — it's a context.**

```rust
// Retained: owns a tree, layout is a real computation, paints incrementally.
pub struct Document { arena: Arena<Node>, root: NodeId, dirty: DirtySet }

impl Content for Document {
    fn measure(&mut self, avail: Size) -> Measure { Measure::Exact(self.layout(avail)) }
    fn paint(&mut self, s: &mut Surface<'_>) { self.walk_dirty(|n, s| n.draw(s), s); }
}

// Immediate: the handle, like CanvasRenderingContext2D. NOT Content.
pub struct Canvas<'a, 'b> { surface: &'b mut Surface<'a>, stack: Vec<GfxState> }

// Content lives on the closure wrapper instead.
pub struct Paint<F>(pub F);
impl<F: FnMut(&mut Canvas<'_, '_>)> Content for Paint<F> {
    fn paint(&mut self, s: &mut Surface<'_>) { (self.0)(&mut Canvas::new(s)); }
    // measure() defaults to Unknown — correct, not a wart
}
```

Note the **two lifetimes** on `Canvas`. A single `&'a mut Surface<'a>` makes the borrow
invariant and effectively unusable; this bites within the first hour.

Document's public API is DOM-like (`insert` / `remove` / `get_mut` / `query(Selector)`);
Canvas is context-like (`save` / `restore` / `clip` / `move_to` / `text` / `fill_rect` /
`stroke_rect` / `set_fg`).

### Surface is the floor

```
user closure
│
Document ──painter──►  Canvas  ──► Surface ──► Layer::buffer
```

Document's internal painter can use `Canvas` too — it's just ergonomics over `PaintSurface`.
**`PaintSurface` stays the only thing that touches cells**, so clipping and damage tracking
exist in exactly one place.

Damage then flows without any content cooperating: layer `buffer.damage` → unioned and
translated by `compose()` into `back.damage` → Presenter diffs only those rows →
`DrawList`.

---

## 9. Inline mode + scrolling

**Status: the named field exists; the hard half does not.**

In fullscreen you use absolute `CUP`. In inline the band floats — the terminal can scroll
it out from under you, and there's no reliable way to learn that happened. So the honest
version of "one place branches on `Mode`" is *two* places: `Geometry::solve` (layout) and
the Encoder (addressing).

Make that second branch explicit and named rather than scattering `if mode == Inline`
through the emit path:

```rust
pub enum Anchor { Absolute, Origin(Point) }
```

`Encoder::reanchor` is the one place this is decided, and it is the only other
place `Screen` is read. `Anchor::Origin` translates viewport-local points into
screen addresses and then still emits `CUP` — which is correct **only while the
region's absolute origin is known**. It does not yet do the genuinely hard
thing: addressing with no absolute form at all (CR + relative planning,
delayed-wrap recovery, `scroll_height`-forced `\n`). That machinery exists in
the *old* `rendering/encoder.rs` and has not been ported. So inline here is
honest about layout and provisional about addressing.

---

## 10. The style ↔ device seam

**Status: the seam is closed and has one name. The edge-snapping walk is still not
written.**

`Document::measure` returns `Size` (cells) and is the single `f32 → u16` conversion.
Resolution of authored intent — the `Length` → `u16` conversion — happens in exactly
one function, `Length::resolve`, reached only through `Layer::resolve`.

### The regression this section exists to prevent

An experiment pushed `Dimensions` *up* the pipeline: `Draw::measure -> Dimensions` and
`Geometry.content: Dimensions`. It broke five tests, and the interesting part is *how*
— each symptom is the type being wrong in a different place:

- `Document::measure` had to wrap a concrete `u16` back up in `Length::Value`, and
  invent `Length::Auto` when there was no root layout. **Inventing intent from a
  failed measurement.**
- The renderer then had to unwrap it and *couldn't*. The line it produced was
  `size.width.map_or(measured.width, measured.width)` — the running maximum passed as
  both the percentage basis and the auto fallback. When no sensible expression exists
  at a seam, the type crossing it is wrong.
- `draw.rs` grew a `cells()` helper whose whole job was undoing the wrapping, with
  `Available::Min | Max => 0` as the basis. Dead on arrival, never called.
- It contradicted §2's own invariant: *the pipeline must be unable to represent
  `Length::Auto`.*

**Root cause: `Length::map(v) = map_or(v, v)`.** `map_or(basis, default)` is the right
primitive — `Value(n) → n`, `Percent(p) → basis × p`, `Auto → default` — but `map`
collapses the two arguments into one, and *that collapse silently declares "auto means
fill"*, which is a policy decision with no business inside an arithmetic helper. With
the collapse in place, `LayerId` read `Auto` two contradictory ways sixteen lines apart:

```rust
if !self.size.is_auto() { … }      // measure(): Auto means "ask the content"
self.size.map(viewport)            // bounds():  Auto means "fill the viewport"
```

Which is why `fill_takes_the_viewport` passed on the second reading while
`placement_sized_layers_never_ask_the_content` failed on the first. That is not a test
bug — it is a design contradiction surfacing as one.

**The fix is a signature, not a patch.** `map`/`map_or` are gone; what replaced them
cannot be called without saying what `Auto` means:

```rust
impl Dimension {
    /// Value(n) → n · Percent(p) of a definite basis → p of basis · otherwise None
    pub fn resolve(self, space: Space) -> Option<u16>;
    pub fn needs_content(self, space: Space) -> bool;   // == resolve(space).is_none()
}
```

`space` is a `Space` rather than a `u16` on purpose: that is what lets a percentage of
an *indefinite* axis fall back to auto — taffy's own rule — which is the single
property that makes one layer default correct in both modes (§7).

The signature shipped here differs from the sketch in one way, and it matters. The
sketch took `intrinsic: u16` as a third parameter, which forces every caller to have a
measurement in hand *before* it knows whether one is needed — and that pressure is what
put the measurement in a field on `LayerId` in the first place. Returning `Option` instead
splits the question in two: arithmetic answers itself, and `None` names the one case
that has to go ask. `Layer::resolve` supplies the fallback with `unwrap_or(content.width)`
at a call site that measured, deliberately, one line earlier. See §7.2 and §7.3.

### Rounding policy: **snap edges, not sizes**

If each node's width is `ceil()`ed independently, adjacent siblings each grow by up to a
cell — you get 1-cell seams and overlaps that drift as you nest. Convert *absolute
coordinates* instead:

```rust
let l = layout.location.x.floor() as u16;
let r = (layout.location.x + layout.size.width).ceil() as u16;
let width = r - l;
```

Shared edges land on the same cell by construction, because both siblings computed it
from the same `f32`. Node width becomes *derived*, never independently rounded. Do it
once during the layout walk, store `Bounds<u16>` per node, and nothing downstream ever
sees a float.

**This walk is not yet written.** It was one of the two candidate next steps.

### Units and aspect ratio

Layout units are **unitless = cells**. `padding: 1` means one cell, percentages are
unaffected, snapping stays exact because everything is integral.

That leaves `aspect_ratio` as the only property needing correction, since terminal cells
are roughly 1:2, not square:

```
taffy_ratio = visual_ratio / cell_aspect      // cell_aspect = cell_w / cell_h ≈ 0.5
```

So `aspect_ratio: 1.0` → taffy sees `2.0` → 20 cols × 10 rows → visually square. Put
`cell_aspect: f32` in the layout context (default 0.5, overridable from real terminal cell
metrics) and confine it to `impl From<Style> for taffy::Style`. Nothing else in the
pipeline learns that pixels exist.

**Write this down as a doc comment on the layout context** — "layout is in cells except
`aspect_ratio`, which is visual" is exactly the kind of thing that gets silently "fixed"
in six months.

### Resolved in this session

All of these were found in the style crate and fixed by Nico:

- `Edges::horizontal` / `Edges::vertical` were both identical to `all` (copy-paste). Now
correct, using `ZERO` as the neutral — not `AUTO`, since `Auto` collapses to zero for
padding but means *centering* for margin.
- `impl From<i32> for Available` did `value as u32`; `-1` became ~4 billion and reached
taffy as a definite size. Silent, surfacing three layers away.
- `Length::MAX = Percent(1.0)` renamed → `FULL` — **applied this session**, it had
been recorded as done but never landed (it means 100%; `Value(u32::MAX)` is
larger).
- `Space::definite()` accepted the indefinite variants `Available::Min`/`Max`.
- `Space` vs `Size` — one letter apart, both sizes, distinction invisible at the call
site.
- **`Available::Pixel` → `Available::Definite`.** Nico's rename, and better than what was
suggested: it matches taffy's own vocabulary, matches the rest of the enum, and stays
unitless — so the unit is fixed by whoever calls `measure`, and aspect ratio can be
applied contextually in the renderer. (The variant is `Available::Value` in the tree
today, matching `Length::Value`; `Available::is_definite()` / `definite()` carry the
word.)

### Also cut, same session

- `Space::definite(impl Into<Available>)` **accepted the indefinite variants** — a
constructor named `definite` that takes `Available::Min` is a lie the type system was
willing to tell. Now takes a `u32`.
- `Space::min()` / `Space::max()` / `Dimensions::Auto()` were exact duplicates of the
`MIN` / `MAX` / `AUTO` constants. Gone.
- `Dimensions::is_value()` / `is_percent()` were unused, and `is_auto()` was
all-axes — the wrong question now that resolution is per axis. Replaced by
`Dimension::needs_content(space)`, which was `is_resolveable(space)` and returned
`true` exactly when the dimension was *not* resolvable by arithmetic. A predicate
whose name means its opposite is a bug with a fuse in it; §7.3 lit it.
- `impl Bounded for Geometry` was 65 lines forwarding to `self.viewport`, and its
`size()` shadow-collided with the inherent `Geometry::size()`. `Screen` is not a
rectangle; it *has* one (`viewport()`). Gone — the one real consumer was
`geometry.width()` in the encoder, now `geometry.size().width`.

---

## 11. Open questions

1. **`Rect::to_local` uses saturating sub**, so a `Rect` partially left of the origin
clamps rather than going negative. Correct if you always intersect *before* reframing;
wrong if you ever reframe first. Options: document the ordering, return `Option`, or
`debug_assert` containment. Leaning debug-assert — it's a caller bug, not a data
condition.
2. **`Rect::rows()` is `u16`-only** (generic ranges need `Step`). Fine today; needs a
`Step` bound or a macro if `Rect<u32>` scrollback appears.
3. **`Bounds` public / `Rect` `pub(crate)`?** Proposed in §3, not decided.
4. **Canvas auto-fit.** A Canvas has nothing to measure before it paints, so an `Auto`
axis on a Canvas layer has no honest answer. Options: (a) require a definite
`Dimensions` (`Value`, or `Percent` against a definite axis), (b) derive from the
previous frame's damage extent — one frame of lag on growth, visible as a one-frame
clip, (c) paint into an unbounded scratch buffer then measure — correct but allocates.
Recommendation is (a) default, (b) opt-in behind `Canvas::auto_fit()`. Today (a) is what
happens silently: `Draw::measure` on a Canvas would return `Size::ZERO` and the layer
resolves to empty. That should be a loud configuration error, not a blank region.

---

## 12. Next steps

The pipeline now runs end to end: `Program::frame` does
probe → fit → compose → diff → encode → swap → commit, and the module's tests
assert real bytes (a clean frame costs zero, a changed word re-emits only that
run, a resize repaints in full). 34 tests in `next::`, all green.

**Open naming question, not yet decided.** `Length` is the singular of `Dimensions`,
which reads wrong because it *is* wrong: taffy calls this type `Length`, and in CSS
a `<length>` is specifically an absolute measure — `auto` and `<percentage>` are not
lengths. Renaming `Length` → `Length` makes the whole vocabulary compose and mirror
taffy exactly:

| kosmos | taffy | role |
|---|---|---|
| `Length` (was `Length`) | `Length` | one axis of intent |
| `Dimensions` = `Size<Dimension>` | `Size<Dimension>` | both axes of intent |
| `Available` | `AvailableSpace` | one axis of offer |
| `Space` = `Space` | `Size<AvailableSpace>` | both axes of offer |
| `Size` = `Size<u16>` | — | measured fact, in cells |

~156 occurrences, concentrated in `style/geometry.rs` and `style/style.rs`; mechanical.

What it deliberately does **not** do yet, roughly in priority order:

1. **Scroll.** `Geometry::scroll` / the `offset` field / `Change::Scroll` were
removed rather than left half-wired: applying an offset needs a negative
translation, which the unsigned drawing context cannot express, so it wants
the old runtime's scratch-buffer path (paint the full content, blit the
visible window). A field that is tracked, flagged dirty and then silently
ignored is worse than an absent one. This also gates inline overflow
(bottom-anchored content taller than the terminal).
2. **`PaintSurface` with automatic damage** (§8), then per-layer retained buffers
(§7) and the damage translation into `back`. Today's backstop is the full
front/back cell diff, which is correct but O(cells) per frame.
3. **Byte-minimizing `RenderCommand`s** — `ClearRow`/EL, ECH, REP, ICH/DCH,
`Scroll`/DECSTBM. All exist in the old `rendering/` pipeline with a SimTerm
oracle behind them; the port is mostly moving code, and the oracle should
come with it.
4. **Real inline addressing** in the Encoder (§9) — the CR-relative path, not
just the anchor field.
5. The taffy layout walk with edge-snapping (§10).

---

## Appendix: what already exists

- `screen.rs` — `Point`, `Size`, `Edges`, `Bounds`, `Rect`, `Scalar`, `Delta`, and the
conversions. Compiles on stable rustc 1.97, 12/12 tests pass. The `Point`/`Size`/`Edges`
in that file are stand-ins for the ones already in Nico's crate; the real content is
`Bounds`, `Rect`, `Scalar`, and the conversion pair.
- Nico's existing style crate: `Length`, `Available`, `Space`, `Size`, `Gap`, `Edges`, with
taffy conversions — post-fixes from §10.
- An Encoder that already handles inline scrolling to some degree, currently branching on
`if mode == Inline`.

```asm
//! Geometry core: `Bounds` is storage, `Rect` is computation.
//!
//! # Roles
//!
//! - [`Bounds`] (`origin` + `size`) is what you **store**. Translation touches
//!   `origin` only, so `size` is preserved by construction. Layers, viewports
//!   and buffers are all `Bounds`.
//! - [`Rect`] (`min` + `max`, **max exclusive**) is what you **compute with**.
//!   Intersection and containment are one op. Clip stacks and damage sets are
//!   `Rect`. Derive it, use it, drop it — don't persist it.
//!
//! # Invariants
//!
//! `Rect` is always normalized: `min <= max` componentwise, on every axis.
//! Fields are private and every constructor normalizes, so an inverted `Rect`
//! cannot exist and [`Rect::size`] is total.

use core::ops::Range;

// ---------------------------------------------------------------------------
// Scalar
// ---------------------------------------------------------------------------

/// The numeric domain geometry is generic over.
///
/// Deliberately narrow: integers only. Style types (`Size<Length>`,
/// `Edges<Length>`) share the *containers* but not this trait, which is what
/// keeps `Length::Auto` out of the render pipeline by construction.
pub trait Scalar: Copy + Ord + Sized {
    const ZERO: Self;
    fn sat_add(self, rhs: Self) -> Self;
    fn sat_sub(self, rhs: Self) -> Self;
}

macro_rules! impl_scalar {
    ($($t:ty),* $(,)?) => {$(
        impl Scalar for $t {
            const ZERO: Self = 0;
            #[inline]
            fn sat_add(self, rhs: Self) -> Self { self.saturating_add(rhs) }
            #[inline]
            fn sat_sub(self, rhs: Self) -> Self { self.saturating_sub(rhs) }
        }
    )*};
}

impl_scalar!(u16, u32, usize, i16, i32, isize);

// ---------------------------------------------------------------------------
// Point
// ---------------------------------------------------------------------------

/// A position. Note: **no `Ord`** — a derived lexicographic ordering would be
/// silently wrong wherever you meant componentwise. Use [`Point::component_min`]
/// / [`Point::component_max`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Point<T = u16> {
    pub x: T,
    pub y: T,
}

/// A signed offset: scroll deltas, anchor drift, damage translation.
pub type Delta = Point<i16>;

impl<T> Point<T> {
    pub const fn new(x: T, y: T) -> Self {
        Self { x, y }
    }
}

impl<T: Scalar> Point<T> {
    pub fn zero() -> Self {
        Self::new(T::ZERO, T::ZERO)
    }

    #[inline]
    pub fn component_min(self, other: Self) -> Self {
        Self::new(self.x.min(other.x), self.y.min(other.y))
    }

    #[inline]
    pub fn component_max(self, other: Self) -> Self {
        Self::new(self.x.max(other.x), self.y.max(other.y))
    }
}

impl Point<u16> {
    /// Apply a signed offset, clamped to the addressable plane.
    #[inline]
    pub fn translate(self, by: Delta) -> Self {
        Self::new(
            self.x.saturating_add_signed(by.x),
            self.y.saturating_add_signed(by.y),
        )
    }
}

// ---------------------------------------------------------------------------
// Size
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Size<T = u16> {
    pub width: T,
    pub height: T,
}

impl<T> Size<T> {
    pub const fn new(width: T, height: T) -> Self {
        Self { width, height }
    }
}

impl<T: Scalar> Size<T> {
    pub fn zero() -> Self {
        Self::new(T::ZERO, T::ZERO)
    }

    /// Empty on *either* axis means empty: nothing can be drawn into it.
    pub fn is_empty(&self) -> bool {
        self.width == T::ZERO || self.height == T::ZERO
    }
}

// ---------------------------------------------------------------------------
// Edges
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Edges<T = u16> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl<T> Edges<T> {
    pub const fn new(top: T, right: T, bottom: T, left: T) -> Self {
        Self { top, right, bottom, left }
    }
}

impl<T: Copy> Edges<T> {
    pub const fn all(v: T) -> Self {
        Self::new(v, v, v, v)
    }
}

// ---------------------------------------------------------------------------
// Bounds — the storage type
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bounds<T = u16> {
    pub origin: Point<T>,
    pub size: Size<T>,
}

impl<T> Bounds<T> {
    pub const fn new(origin: Point<T>, size: Size<T>) -> Self {
        Self { origin, size }
    }
}

impl<T: Scalar> Bounds<T> {
    /// A `Bounds` of `size` anchored at the origin.
    pub fn from_size(size: Size<T>) -> Self {
        Self::new(Point::zero(), size)
    }

    pub fn is_empty(&self) -> bool {
        self.size.is_empty()
    }

    /// Derive the computational form.
    ///
    /// `max` is **saturating**: a `Bounds` extending past `T::MAX` yields a
    /// `Rect` clamped to the addressable plane. That is the right answer for
    /// clipping — you cannot draw past the end — but it means
    /// `Bounds -> Rect -> Bounds` is not identity in that extreme.
    pub fn to_rect(self) -> Rect<T> {
        Rect {
            min: self.origin,
            max: Point::new(
                self.origin.x.sat_add(self.size.width),
                self.origin.y.sat_add(self.size.height),
            ),
        }
    }

    /// Shrink by `edges`, saturating to empty rather than inverting.
    pub fn inset(self, edges: Edges<T>) -> Self {
        Self::new(
            Point::new(
                self.origin.x.sat_add(edges.left),
                self.origin.y.sat_add(edges.top),
            ),
            Size::new(
                self.size.width.sat_sub(edges.left).sat_sub(edges.right),
                self.size.height.sat_sub(edges.top).sat_sub(edges.bottom),
            ),
        )
    }

    /// Round-trip through `Rect` for the one operation `Bounds` is bad at.
    pub fn intersect(self, other: Self) -> Option<Self> {
        self.to_rect().intersect(other.to_rect()).map(Bounds::from)
    }
}

impl Bounds<u16> {
    /// Move without resizing. `size` is untouched — this is the property that
    /// makes `Bounds` the storage type.
    #[inline]
    pub fn translate(self, by: Delta) -> Self {
        Self::new(self.origin.translate(by), self.size)
    }
}

// ---------------------------------------------------------------------------
// Rect — the computational type
// ---------------------------------------------------------------------------

/// A half-open rectangle: `min` inclusive, `max` **exclusive**.
///
/// `Rect { min: p, max: p }` is empty, not one cell.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect<T = u16> {
    min: Point<T>,
    max: Point<T>,
}

impl<T: Scalar> Rect<T> {
    /// Normalizes: any two corners in any order produce a valid `Rect`.
    pub fn new(a: Point<T>, b: Point<T>) -> Self {
        Self {
            min: a.component_min(b),
            max: a.component_max(b),
        }
    }

    #[inline]
    pub fn min(&self) -> Point<T> {
        self.min
    }

    #[inline]
    pub fn max(&self) -> Point<T> {
        self.max
    }

    /// Total: normalization guarantees `max >= min`.
    pub fn size(&self) -> Size<T> {
        Size::new(self.max.x.sat_sub(self.min.x), self.max.y.sat_sub(self.min.y))
    }

    pub fn is_empty(&self) -> bool {
        self.max.x <= self.min.x || self.max.y <= self.min.y
    }

    /// Exclusive `max`: a point on the right or bottom edge is outside.
    pub fn contains(&self, p: Point<T>) -> bool {
        p.x >= self.min.x && p.x < self.max.x && p.y >= self.min.y && p.y < self.max.y
    }

    pub fn contains_rect(&self, other: Self) -> bool {
        other.is_empty()
            || (other.min.x >= self.min.x
                && other.min.y >= self.min.y
                && other.max.x <= self.max.x
                && other.max.y <= self.max.y)
    }

    /// `None` when the result would be empty — the clip-stack skip signal.
    ///
    /// Never returns an inverted or zero-area `Rect`, so callers cannot
    /// accidentally allocate a wrapped-around `size()`.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let r = Self {
            min: self.min.component_max(other.min),
            max: self.max.component_min(other.max),
        };
        (!r.is_empty()).then_some(r)
    }

    /// Empty operands are identities, so this folds correctly over a damage set
    /// seeded with `Rect::default()`.
    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            min: self.min.component_min(other.min),
            max: self.max.component_max(other.max),
        }
    }

    /// Reframe into a child's coordinate space (subtract its origin).
    pub fn to_local(self, origin: Point<T>) -> Self {
        Self {
            min: Point::new(self.min.x.sat_sub(origin.x), self.min.y.sat_sub(origin.y)),
            max: Point::new(self.max.x.sat_sub(origin.x), self.max.y.sat_sub(origin.y)),
        }
    }

    /// Reframe into the parent's coordinate space (add its origin), clamped to
    /// the addressable plane. Use for lifting layer damage into `back` coords.
    pub fn to_global(self, origin: Point<T>) -> Self {
        Self {
            min: Point::new(self.min.x.sat_add(origin.x), self.min.y.sat_add(origin.y)),
            max: Point::new(self.max.x.sat_add(origin.x), self.max.y.sat_add(origin.y)),
        }
    }
}

impl Rect<u16> {
    /// Row-major spans — what blitting and damage walking actually want.
    pub fn rows(&self) -> impl Iterator<Item = (u16, Range<u16>)> + '_ {
        let span = self.min.x..self.max.x;
        (self.min.y..self.max.y).map(move |y| (y, span.clone()))
    }
}

// ---------------------------------------------------------------------------
// Conversions
// ---------------------------------------------------------------------------

impl<T: Scalar> From<Bounds<T>> for Rect<T> {
    fn from(b: Bounds<T>) -> Self {
        b.to_rect()
    }
}

/// Infallible: normalization means `size()` can never underflow.
impl<T: Scalar> From<Rect<T>> for Bounds<T> {
    fn from(r: Rect<T>) -> Self {
        Bounds::new(r.min, r.size())
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: u16, y: u16) -> Point<u16> {
        Point::new(x, y)
    }
    fn r(x0: u16, y0: u16, x1: u16, y1: u16) -> Rect<u16> {
        Rect::new(p(x0, y0), p(x1, y1))
    }

    #[test]
    fn max_is_exclusive() {
        let a = r(0, 0, 2, 2);
        assert_eq!(a.size(), Size::new(2, 2));
        assert!(a.contains(p(1, 1)));
        assert!(!a.contains(p(2, 2)));
        assert!(r(5, 5, 5, 5).is_empty());
    }

    #[test]
    fn touching_rects_do_not_intersect() {
        assert_eq!(r(0, 0, 2, 2).intersect(r(2, 0, 4, 2)), None);
        assert_eq!(r(0, 0, 4, 4).intersect(r(2, 2, 6, 6)), Some(r(2, 2, 4, 4)));
        assert_eq!(r(0, 0, 1, 1).intersect(r(9, 9, 10, 10)), None);
    }

    #[test]
    fn disjoint_intersection_never_wraps() {
        // The bug this API exists to prevent: u16 underflow producing a
        // ~65k-wide clip rect and a buffer index panic three layers away.
        let clip = r(0, 0, 10, 10).intersect(r(20, 20, 30, 30));
        assert!(clip.is_none());
    }

    #[test]
    fn constructor_normalizes_inverted_corners() {
        assert_eq!(Rect::new(p(9, 9), p(3, 3)), r(3, 3, 9, 9));
    }

    #[test]
    fn union_treats_empty_as_identity() {
        let empty = Rect::<u16>::default();
        let a = r(4, 4, 6, 6);
        assert_eq!(empty.union(a), a);
        assert_eq!(a.union(empty), a);

        // Folding a damage set from an empty seed.
        let damage = [r(1, 1, 2, 2), r(8, 8, 9, 9)]
            .into_iter()
            .fold(empty, Rect::union);
        assert_eq!(damage, r(1, 1, 9, 9));
    }

    #[test]
    fn bounds_translate_preserves_size_at_the_edge() {
        let b = Bounds::new(p(u16::MAX - 4, 0), Size::new(8, 3));
        let moved = b.translate(Delta::new(10, 0));
        assert_eq!(moved.size, Size::new(8, 3), "size must survive clamping");
        assert_eq!(moved.origin.x, u16::MAX);

        // The same move expressed as min/max silently shrinks to nothing —
        // this is why Rect is not the storage type.
        let as_rect = b.to_rect();
        let naive = Rect {
            min: as_rect.min().translate(Delta::new(10, 0)),
            max: as_rect.max().translate(Delta::new(10, 0)),
        };
        assert_ne!(naive.size(), Size::new(8, 3));
    }

    #[test]
    fn roundtrip_is_identity_away_from_saturation() {
        let b = Bounds::new(p(3, 7), Size::new(20, 5));
        assert_eq!(Bounds::from(Rect::from(b)), b);
    }

    #[test]
    fn inset_saturates_to_empty() {
        let b = Bounds::new(p(0, 0), Size::new(4, 4));
        assert_eq!(b.inset(Edges::all(1)), Bounds::new(p(1, 1), Size::new(2, 2)));

        let crushed = b.inset(Edges::all(9));
        assert!(crushed.is_empty());
        assert!(crushed.to_rect().is_empty());
        assert_eq!(crushed.to_rect().size(), Size::new(0, 0));
    }

    #[test]
    fn local_global_reframing() {
        // A layer at (10, 5) reports damage in its own coordinates.
        let layer = Bounds::new(p(10, 5), Size::new(20, 8));
        let local_damage = r(0, 0, 4, 2);

        let global = local_damage.to_global(layer.origin);
        assert_eq!(global, r(10, 5, 14, 7));

        // Clipped against the layer, then folded into the back buffer.
        let visible = global.intersect(layer.to_rect()).unwrap();
        assert_eq!(visible, r(10, 5, 14, 7));
        assert_eq!(visible.to_local(layer.origin), local_damage);
    }

    #[test]
    fn offscreen_layer_contributes_no_damage() {
        let viewport = Bounds::from_size(Size::new(80, 24)).to_rect();
        let layer = Bounds::new(p(200, 200), Size::new(10, 10));
        assert!(layer.to_rect().intersect(viewport).is_none());
    }

    #[test]
    fn rows_yields_clipped_spans() {
        let clip = r(2, 1, 5, 3);
        let spans: Vec<_> = clip.rows().collect();
        assert_eq!(spans, vec![(1, 2..5), (2, 2..5)]);
    }

    #[test]
    fn signed_scalars_work() {
        let d: Rect<i16> = Rect::new(Point::new(-4, -4), Point::new(4, 4));
        assert_eq!(d.size(), Size::new(8, 8));
        assert!(d.contains(Point::new(-1, 0)));
    }
}
```