# NEXT

Ideas that came out of the Runtime ↔ Program ↔ Document ↔ Presenter/Encoder ↔
Buffer review but were deliberately *not* done in that pass. Each entry says
what it is, why it's worth doing, and what it waits on. Ordered roughly by
leverage, not effort.

## Buffer views (`BufferView` / `BufferViewMut`)

A borrowed sub-rectangle of a `Buffer` that itself acts like a buffer
(width/height + row access, maybe the whole `BufferIndex` family). This is
the primitive several features currently work around by copying:

- The inline overflow paint copies the visible window out of the tall
  `overflow` scratch into the back buffer every frame. A view would let the
  presenter diff against a *window* of the content buffer directly.
- Split-screen / widget composition: paint a document into a view of a
  shared buffer instead of clipping via the drawing context.
- `Presenter::present(prev, next)` could take `impl BufferLike`, opening the
  door to presenting any window of any buffer.

Waits on: deciding whether `BufferIndex`'s flat-slice model (rows are
contiguous) can be generalized to strided views without slowing the hot
diff path. Rows of a view are *not* contiguous in the parent, so `get_row`
stays cheap but flat ranges don't exist — the diff (`DirtySpans`) walks
rows anyway, so this is likely fine.

## Scrollback-preserving inline overflow

Today, content taller than the terminal renders bottom-anchored: rows that
leave through the top of the region are simply no longer painted. The
natural next step is to *deposit* them into the terminal's scrollback as
they leave, via the existing `insert_above` dance — then the full transcript
survives above the live region, exactly like a shell. Sketch: when
`Runtime::render` computes a grown `scroll` offset, extract the newly
scrolled-out rows from the previous content buffer, render them to strings
(cells → styled text), and queue them through `Presenter::insert_above`
before the frame. Waits on: cell-run → escape-string rendering (the inverse
of `Buffer::from_lines`), and on styled `insert_above` (below).

## Styled `insert_above`

`Presenter::insert_above` truncates queued lines by cell-measuring the raw
string — escape sequences are counted as cells, so styled history truncates
early. Needs an SGR-aware width scan (skip `ESC [ … m` while measuring).
This is also a prerequisite for scrollback-preserving overflow.

## Canvas inline overflow

Document runtimes scroll when content outgrows the terminal;
`Runtime<Canvas>::set_content_height` still clamps. Immediate mode could get
the same bottom-anchored treatment: let the canvas declare a taller content
height, keep the drawing context over a tall buffer, and copy/view the
bottom window at present time. Waits on: buffer views (to avoid a second
copy path), or simply accepting the same scratch-copy the document path
uses.

## User-controlled viewport scrolling

`Runtime::scroll_offset()` is currently derived (always bottom-anchored).
Expose it: `runtime.scroll_by(n)` / `scroll_to(row)` to let an app peek back
into overflowed content (think `less`-style scrolling of an inline log
region, or a fullscreen pager built on the same machinery). The paint path
already supports an arbitrary offset — only the policy ("always bottom") is
fixed. Decide: is the offset app state (Document should not know) or
runtime state (current shape — probably right)?

## `Element` as an enum of element structs

Today `Element = { kind: ElementKind, style: Style }`. The alternative:

```rust
enum Element<'a> { Div(Div), Paragraph(Paragraph), Span(Span<'a>) }
trait ElementLike { fn style(&self) -> &Style; … }
```

Pros: per-variant fields get a natural home (a future `Input` needs
cursor/selection state; `Paragraph` could own wrap options; `Span` styling
stops pretending it can flex). Cons: every tree access currently does
`element.style` unconditionally — an enum forces dispatch, and the builder
sugar (`Stylize`) would need the trait anyway. Verdict from the review:
wait until a variant actually needs private state (the first real widget),
then do it in one motion. Doing it now buys names, not capability.

## Program/Document API convergence

The `Program::runtime() → runtime.document_mut() → document.insert(...)`
chain is three hops before an app touches its UI. Options considered:

- `Program::document_mut()` passthrough (cheap, worth doing when it hurts).
- Fold `Runtime` into `Program` entirely — rejected for now: headless/test
  callers use `Runtime` without a session, and the split (session+events vs
  frame pipeline) has pulled its weight in tests (`Rig`, PTY harnesses).
- An Elm-ish `App` trait (`fn view(&self, doc: &mut Document)`) on top of
  `Program::run` — the most promising: it would remove the retained-tree
  bookkeeping (`ElementId` juggling) from simple apps while keeping the
  retained document as the fast path. Needs a diffing/reconciliation story
  first.

## Live capability negotiation (existing roadmap)

Still the forcing function for the open `TerminalSession` capability
decision and the `@RESTORE`'d decoder replies; the static `$TERM` tier is
wired (`Capabilities::from_term`). See the presenter roadmap in CLAUDE.md.

## Hard tabs (existing roadmap)

TabStops model + literal `\t` forward / CBT back as extra `Step` candidates
in `relative_move`, gated on `Capabilities::CHT`/`CBT`. See the presenter
roadmap in CLAUDE.md.

## Presenter `is_some` pattern audit

`ScrollDetection::is_some` was renamed to `detect` in the review; the same
"method named like a predicate but returning data" pattern may exist
elsewhere (`Maybe` uses in the drawing layer). Sweep when touching those
files next.
