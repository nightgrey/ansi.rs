# Review — `src/buffer/grapheme/`: structure, naming, API

**Worktree:** `ansi.rs.dev` @ `1de92eb` ("wip")
**Scope:** `src/buffer/grapheme/` — 14 files, 4,071 lines: 2,070 lines of code,
863 lines of `///`, 1,138 lines of tests (77 tests, all passing). **Method:**
read every file, traced every call site in `buffer`, `renderer`,
`mono` and `app`, counted public-API usage, measured type sizes, compiled a
standalone prototype of the proposed traits, and reproduced one UB path.
**Status:** **implemented.** All six decisions (§6) were taken as recommended
and the eight-phase migration (§5) is complete: the module now lives in
[`../src/grapheme`](../src/grapheme/) under the proposed vocabulary. The
resulting design
record — decisions, invariants and the measurements that moved out of the doc
comments — is [`grapheme.md`](grapheme.md). Deviations from this document are
listed in §8.

The module is the best-engineered corner of the crate: the `u32` handle with
width and class in tag bits, the append-only deduping arena, the Latin-1 const
table, the SSE2 segmentation scan, and the classifier's prefilter ordering are
all deliberate and measured. **None of that is in question here.** What follows
is about the *shape* around that substrate: what things are called, where they
live, how many ways there are to say the same thing, and which of those ways
are footguns.

---

## 1. What the module is

```
   &str ──► Segmentation ──┐
   char / u8 ──────────────┼──► Source ──► Graphemes ──► Grapheme (u32) ──► Cell
   Grapheme ───────────────┤                                  │
   Vec / iter ─────────────┘                                  ▼
                                                    GraphemeContextMut (Arena)
                                                        intern / resolve
                                                              ▼
                                                        Cluster<'a> ──► bytes
```

Two boundaries, four nouns:

| Noun             | Size                 | Role                                      | Current name         |
|------------------|----------------------|-------------------------------------------|----------------------|
| `u32` handle     | 4 B                  | what a cell stores; carries width + class | `Grapheme`           |
| resolved text    | 16 B (`Option` 24 B) | what the encoder writes                   | `Cluster<'a>`        |
| intern table     | 72 B + data          | dedupes multi-scalar text                 | `Arena`              |
| one-symbol input | —                    | untyped seam for sinks                    | `Source` / `Sources` |

Measured sizes: `Grapheme` 4 B, `Option<Grapheme>` 8 B, `Cluster` 16 B,
`Option<Cluster>` 24 B, `GraphemeCategory` 1 B, `Arena` 72 B, `Cell` 16 B.

Public surface: **12 types, 6 traits, ~90 public methods and constants** across
2,070 lines of code. That is the number this review is trying to cut.

---

## 2. What to keep, unchanged

Say this up front so nothing below is read as a rewrite proposal:

1. **The 32-bit layout.** Tag + width + class + payload, width and class
   readable without a context. It is what makes layout/diff/damage pure `u32`
   work. Frozen; no proposal touches it.
2. **Append-only arena with content dedup.** No refcounts, no free list, no
   generations. Growth bounded by cluster diversity.
3. **`GraphemeClassifier`'s decision order** (category → prefilter → trie →
   East Asian Width → emoji set) and the Latin-1 const table. The
   whole-code-space
   oracle tests are the best tests in the repo.
4. **The ASCII segmentation fast path**, including the `\r` scan and CRLF
   correctness tests.
5. **One policy, one place.** Every find below is a way the code or docs
   deviate from this principle, not an argument against it.
6. **The carried context** (`impl Sources` sinks take no arena parameter). It is
   the module's best ergonomic idea. It should be easier to spell, not removed.

---

## 3. Findings

Effort: **S** < 1 h, **M** < 1 day, **L** 1–3 days.

### 3.1 Vocabulary

#### F1. The two central names are inverted relative to the whole ecosystem — **L**

`Grapheme` is the 4-byte *handle*; `Cluster` is the *text*. Everywhere else
Unicode is discussed — UAX #29, `unicode-segmentation`, `icu_properties`, and
ratatui itself (`text::Grapheme`, whose payload is the symbol and its width) —
a "grapheme (cluster)" is the *text*. So a reader arriving at
`Grapheme::inline('a')` believes they are
building a grapheme and gets an index.

Evidence: `grapheme.rs:43` (`pub struct Grapheme(u32)`), `cluster.rs:10`
(`pub struct Cluster<'a>(Repr<'a>)`).

Cost: every doc sentence in the module has to disambiguate ("a handle", "a
cluster's text", "inline handle", "resolved cluster"). Ten of the module's 18
public types and traits begin with `Grapheme`, which is why the vocabulary reads
as a family of prefixes rather than four nouns.

Proposal:

| Today                  | Proposed           | Rationale                                                            |
|------------------------|--------------------|----------------------------------------------------------------------|
| `Grapheme` (handle)    | **`Glyph`**        | a glyph is the drawn thing a cell holds; no Unicode meaning to fight |
| `Cluster<'a>` (text)   | **`Grapheme<'a>`** | the ecosystem's word for exactly this: one cluster, resolved         |
| `GraphemeCategory`     | **`Class`**        | see F4                                                               |
| `Graphemes` (iterator) | **`Glyphs`**       | it yields handles                                                    |
| `TryGraphemes`         | **`TryGlyphs`**    |                                                                      |

The rename inverts two names, so it must be done in two commits: rename the
*long* names first (`Graphemes`, `GraphemeError`, `GraphemeContext*`,
`GraphemeCategory`, `GraphemeClassifier`), then bare `Grapheme` → `Glyph`, then
`Cluster` → `Grapheme`. A word-boundary sed is enough; `grapheme` in prose stays
lowercase and unaffected.

#### F2. `inline` and `extended` are four different ideas wearing two words — **M**

- `Grapheme::is_inline()` — the payload is a Unicode scalar (`grapheme.rs:216`).
- `Cluster::is_inline()` — the bytes are materialised rather than borrowed
  (`cluster.rs:136`).
- `Grapheme::inline(source)` — **panics** if the source needs an arena
  (`grapheme.rs:190`).
- `Graphemes::inline(sources)` — **silently substitutes U+FFFD** for anything
  that needs an arena (`graphemes.rs:41`).

So the same word means "exact, panics" in one constructor and "lossy, lies
quietly" in the other. `"e\u{0301}".graphemes()` is lossy;
`Cell::new("e\u{0301}")`
panics; `Grapheme::from_str("e\u{0301}")` panics. Three failure policies, one
vocabulary.

Proposal: name the *encoding*, not the mode, and name the *failure policy* at
each door.

| Concept                        | Proposed                                                            |
|--------------------------------|---------------------------------------------------------------------|
| payload is a scalar            | `Glyph::is_scalar()`                                                |
| payload is an arena slot       | `Glyph::is_interned()`                                              |
| text materialised in the value | `Grapheme::is_materialised()`                                       |
| exact, panics                  | `Glyph::new(source)`                                                |
| exact, fallible                | `Glyph::try_new(source)` / `Intern::intern(source)`                 |
| best-effort list               | `Sources::glyphs()` — documented lossy, `.fallible()` to see errors |
| no arena at all                | `NoArena` (F5), not "null inline"                                   |

#### F3. `MAX_LEN` means 4 in one type and 256 in the type it points into — **S**

`Grapheme::MAX_LEN = 4` (largest inline scalar, `grapheme.rs:54`);
`Arena::MAX_LEN = 256` (largest interned cluster, `arena.rs:92`). Both are
public, adjacent in the docs, and a factor of 64 apart.

Proposal: `Glyph::MAX_INLINE_BYTES` (4) and `Arena::MAX_CLUSTER_BYTES` (256).
`Arena::MAX_SLOTS` → `Arena::CAPACITY`.

#### F4. `GraphemeCategory` is not a category, and `GraphemeClassifier` is not a class — **M**

The enum mixes four unrelated Unicode properties with a buffer sentinel:

- `Control` — `General_Category`
- `Combining` — `Grapheme_Extend` ∪ `Cf` ∪ `Mn` ∪ `Me`
- `Emoji` — `Emoji_Presentation` (and ZWJ/VS16 heuristics)
- `Whitespace` — `Zs`/`Zl`/`Zp`
- `Continuation` — **not Unicode at all**; the second cell of a wide glyph

`GraphemeClassifier` (`category.rs:135`) is a struct with no instances in use,
whose only public method returns `&'static Self` over private fields
(`global()`, `category.rs:212`), and whose `general_category()` returns an
`icu_properties::GeneralCategory` — i.e. the ICU crate leaks into the public API
surface (`category.rs:277`, no call site outside the module).

Proposal:

- `GraphemeCategory` → **`Class`** (3 bits, six values; `Continuation` stays as
  the documented sentinel — do not spend a bit on it, the layout is frozen).
- `GraphemeClassifier` → module **`classify`** with three free functions
  `of_char(char)`, `of_text(&str)`, `ascii(u8)`. A namespace struct with only
  statics is a module with extra steps, and `global()` disappears with it.
- Replace every `(u8, GraphemeCategory)` pair with
  `Metrics { width: u8, class: Class }`. The tuple is read as `.0`/`.1` in ~20
  places and is the main reason the classifier's doc has to explain "reading
  order".
- Move `general_category` and the ICU data behind a private `classify::icu`;
  expose `classify::is_*` predicates only if a consumer appears.

#### F5. `Null` is a crate-root type name for "no arena" — **S**

`pub struct Null;` (`null.rs:9`) is re-exported at the crate root, so
`main::Null` exists. It is a *context* that refuses to allocate.

Proposal: `NoArena`, and keep it public only because it is the default type
parameter of `Glyphs<I, C>`. Better still, delete the read half (it only exists
because `GraphemeContextMut: GraphemeContext`, F12).

### 3.2 Structure

#### F6. Three `mod.rs` files wrapping eleven items, named after the trait instead of the concept — **M**

```
grapheme/
├── grapheme.rs        ← struct Grapheme
├── sources/
│   ├── source.rs      ← trait Source
│   ├── sources.rs     ← trait Sources
│   ├── graphemes.rs   ← struct Graphemes
│   └── segmentation.rs← struct Segmentation + trait GraphemeSegmentation
└── context/
    ├── context.rs     ← traits GraphemeContext*, plus tests using Arena
    ├── arena.rs       ← struct Arena
    └── null.rs        ← struct Null
```

`source.rs` vs `sources.rs` differ by one letter and hold the two traits users
must distinguish; `context/context.rs`, `grapheme/grapheme.rs` are module
inception the lint is configured to tolerate (`module_inception = "allow"`).

Proposal: one file per primary item, flat, no `mod.rs` below the root — the
shape
ratatui uses for `text/`:

```
text/
├── mod.rs          module docs, pipeline diagram, vocabulary table, exports
├── glyph.rs        Glyph — the 4-byte handle
├── grapheme.rs     Grapheme<'a> — resolved cluster text
├── class.rs        Class + Metrics
├── classify.rs     of_char / of_text / ascii, Latin-1 table, prefilters
├── error.rs        InternError
├── source.rs       Source (one symbol) + impls
├── sources.rs      Sources (many symbols) + Sourced + impls
├── clusters.rs     Clusters<'a> — segmentation (was Segmentation)
├── glyphs.rs       Glyphs / TryGlyphs (was Graphemes / TryGraphemes)
├── intern.rs       Intern, Lookup, NoArena
└── arena.rs        Arena
```

#### F7. Glob re-exports hide the module's own surface — **S**

`mod.rs` is six `pub use x::*;` lines. Nothing in the source says what the
module exports, rustdoc orders items by an accident of compilation, and a name
added in any child file silently becomes crate-root API (`lib.rs:44-46` also
glob re-exports `buffer::*`). This is how `Null` and `TryGraphemes` ended up in
the root namespace.

Proposal: explicit re-export lists per module, ordered by the pipeline (handle →
text → input → context). It costs one screen and makes every addition
a deliberate act. Same for `pub use grapheme::*` at the crate root.

#### F8. The module lives under `buffer/` but the renderer depends on it more — **M**

`buffer/` depends on `grapheme/`, and so do `renderer/` (encoder resolves cells
through `Arena`, `command_surface` mints), `mono/`, and `app/`. `Cell` is a
`buffer` concept; the grapheme layer is a peer.

Proposal: move to `../src/grapheme` (a top-level module), export through the
root as
today. Rustdoc paths become truthful (`main::text::Glyph`), and the dependency
graph stops implying that graphemes belong to buffers. Mechanical, no API
change.

#### F9. `Flatten` is cell layout living in the text module — **M**

`Flatten` (`graphemes.rs:227`) turns handles into `(usize, Grapheme)` including
continuation cells, with its own hand-rolled state machine. It is used in
exactly
one place (`command_surface.rs:76`), whose caller immediately casts the column
`x as u16` to build a `Point`. Meanwhile `CellsExt::put` (`cells.rs:61`) does
the
same expansion by hand.

Proposal: move to `buffer/cell/` as `Columns`, item `(u16, Glyph)`, one
implementation used by both `CellsExt::write` and `CommandSurface::text`, and
have it drop non-drawable glyphs in one place (see §3.4 #5).

### 3.3 API shape

#### F10. Sixteen constructors for two questions, and the tiers are not orthogonal — **L**

For one source: `Grapheme::inline`, `Grapheme::try_inline`,
`Grapheme::extended`,
`Grapheme::try_extended`, `Source::inline`, `Source::try_inline`,
`Source::try_extended`, `Source::extended` — the `Grapheme::` ones are verbatim
forwards to the `Source::` ones (`grapheme.rs:174-212`). For many:
`Graphemes::inline`, `Graphemes::try_inline`, `Graphemes::extended`,
`Graphemes::try_extended`, plus `Sources::graphemes`, `Sources::try_graphemes`,
plus `TryGraphemes::inline`/`extended`. Plus three policy converters:
`fallible()`, `or_replacement()`, `with_context()`.

That is **16 public constructors** for two questions: *do I have one or many?*
and *do I have an arena?* — with two of the answers spelled `inline` and two
spelled `extended` regardless of which question was asked.

Proposal — three doors, by what the caller already holds:

| Situation                             | Call                                                                  |
|---------------------------------------|-----------------------------------------------------------------------|
| a `char`                              | `Glyph::from(c)`                                                      |
| a `&str` known to be one scalar       | `Glyph::try_from(s)` / `s.parse::<Glyph>()`                           |
| any source, panicking on multi-scalar | `Glyph::new(source)`                                                  |
| a source and an arena                 | `arena.intern(source) -> Result<Glyph, InternError>`                  |
| sources, no arena                     | `sources.glyphs()` (best-effort, documented)                          |
| sources and an arena                  | `sources.with_arena(&mut arena)` or `sources.glyphs().with_arena(..)` |
| errors instead of U+FFFD              | `.fallible()`                                                         |

`Graphemes::inline/extended/try_inline/try_extended` and
`Grapheme::inline/try_inline/extended/try_extended` all disappear; `.glyphs()`
and `.with_arena()` are the whole list. The one-round-trip rule survives because
`Sources for Glyphs { type Iter = Self }`.

#### F11. `AllocationRequested` is a router wearing an error — **M**

`GraphemeError` (`error.rs:10`) has three variants, one of which is documented
as
"a routing signal rather than a failure". Every fallible path therefore has to
`match` to tell "expected" from "fatal":

```rust
// sources/source.rs:223
self.try_inline().or_else(|error| match error {
    GraphemeError::AllocationRequested { .. } => ctx.try_intern(self),
    _ => Err(error),
})
```

Proposal: a routing signal is an `Option`, and only the context can fail:

- `Glyph::try_new(source) -> Option<Glyph>` ("this needs an arena")
- `InternError { TooLong { len }, Full }` — the two conditions the arena can
  actually refuse.

This also deletes `GraphemeError`'s `len` field from the inline path entirely.

#### F12. Three context traits where two do, and the third exists for a reason that is false — **L**

`GraphemeContextMutExt` (`context.rs:63`) is a blanket-implemented extension
trait
whose justification, in the arena docs (`arena.rs:28-35`), is:

> The inherent methods here are the *primitives* … plus the generic conveniences
> a `dyn`-compatible trait can't express (`insert`). … Everything derivable from
> the primitives … is written **once**, as a provided method on
> `GraphemeContext` / `GraphemeContextMut`.

Two problems. First, `dyn` compatibility does allow generic methods — rustc
allows any method with `where Self: Sized`, and the trait stays object-safe for
the rest. Verified by compiling a standalone prototype:

```rust
pub trait Intern {
    fn intern(&mut self, text: &str) -> Result<Glyph, InternError>;
    fn insert(&mut self, source: impl Source) -> Result<Glyph, InternError>
    where Self: Sized { /* ... */ }
}
// still fine:
let ctx: &mut dyn Intern = &mut arena;
```

Second, `GraphemeContextMut: GraphemeContext` forces every write context to also
be a read context, which is why `Null` has to implement both and why
`Glyphs<I, C: GraphemeContextMut>` demands more than minting needs.

Proposal: two independent traits, no `Ext`, one implementor each:

```rust
pub trait Intern  { fn intern(&mut self, text: &str) -> Result<Glyph, InternError>; }
pub trait Lookup  { fn text(&self, glyph: Glyph) -> Option<Grapheme<'_>>; }
```

with `insert(impl Source) where Self: Sized` provided on `Intern`, and
`text_or`/`holds`/`len`/`is_empty` provided on `Lookup`.
`impl Intern for &mut C`
and `impl Lookup for &C` stay (they are what let `&mut arena` be a context).
`NoArena` implements only `Intern`. Note: `Resolve` would read better than
`Lookup`, but `geometry::Resolve` is already imported in `buffer/index/*`.

Also pick one home per operation on `Arena`: `get` is an inherent method
(`arena.rs:129`) *and* a trait method that forwards to it (`:250`), `len`
likewise (`:167`, `:255`), and `try_insert` exists both inherent (`:152`) and as
a provided `GraphemeContextMutExt` method with identical semantics. Every one of
these is a second spelling for a reader to choose between.

#### F13. `Source` restates policy once per input type — exactly what its own docs say it fixed — **L**

`sources/source.rs:1-11` opens with:

> One enum, one conversion trait. Every source-side *policy* — classification,
> control-ness, the inline-or-intern decision — lives on the enum, written once.
> […] The predecessor was a `Source` *trait* that restated the policy once per
> input type. It drifted twice.

There is no enum. There is a 12-method trait (six of them required) with
per-type
impls, and the drift is visible in it: `u8::classify` asserts ASCII while
`u8::is_control` and
`u8::len_utf8` are total (`source.rs:149-185`); `str`'s `is_control` walks the
base scalar while `char`'s calls `char::is_control`; `Grapheme` overrides
`classify`, `display_width`, `column_width` by hand.

Cost at the seam: any new input type must implement six required methods
correctly, and a sink that wants "anything that is one grapheme" has to accept
whatever the implementor got wrong.

Proposal: make the doc true — **one required method**, everything else provided:

```rust
pub trait Source {
    /// The source's text, when it has any to lend.
    fn text(&self) -> Option<Grapheme<'_>>;
    /// The handle itself, when the source already is one.
    fn glyph(&self) -> Option<Glyph> { None }

    fn try_glyph(&self) -> Option<Glyph> { /* glyph(), else Glyph::try_from(text) */ }
    fn classify(&self) -> Metrics { /* glyph tags, else classify::of_text */ }
    fn width(&self) -> u8 { self.classify().width }
    fn cells(&self) -> u8 { self.width().max(1) }
}
```

Three properties fall out for free:

1. `u8` becomes total or explicitly asserting in **one** place (`text()`), so
   the
   `source.rs:149` asymmetry cannot recur.
2. `is_control`, `len_utf8`, `is_empty`, `class`, `display_width`,
   `try_inline`, `inline`, `try_extended`, `extended`, `as_cluster` leave the
   public trait — none of them has a call site outside the module except
   `column_width` (4 sites) and `classify` (benches only).
3. `impl<S: Source + ?Sized> Source for &S` shrinks to two lines.

The `enum` the doc describes is the alternative end state
(`enum Symbol<'a> { Char(char), Ascii(ascii::Char), Text(&'a str), Glyph(Glyph) }`
plus `impl Into<Symbol>`), which would be more honest still — but it cannot
carry an owned `String` source, which the crate uses (`cells.rs:174`). Worth
deciding explicitly; see §6 D5.

#### F14. `Glyph`'s raw bits are public with debug-only validation — **S**

Six public doors to the encoding: `from_raw_parts`, `from_extended_raw_parts`,
`from_bits`, `to_bits`, `to_value`, `as_slot` (`grapheme.rs:75-352`), plus
`PAYLOAD_MASK` at `pub(crate)`. `from_raw_parts` checks `width <= 2` with
`debug_assert!` only, so safe code in a release build can mint a width-3 handle
and break every layout assumption in the buffer.

Proposal:

- `pub(crate) fn from_parts(payload: u32, metrics: Metrics)` and
  `pub(crate) fn interned(slot: u32, metrics: Metrics)`; the only callers are
  the
  three constants and `Arena`.
- `to_u32`/`from_u32` stay public as *the* wire form (one pair, documented as
  "round-trips a handle you already own; not a constructor").
- `to_value` and `as_slot` become `slot()` (one method, `Option<u32>`).
- `Grapheme::from_str` (inherent, panicking,
  `#[allow(clippy::should_implement_trait)]`)
  and `try_from_str` collapse into the two std traits the type already
  implements: `TryFrom<&str>` and `FromStr` (both fallible, no panic, no
  `from_str` shadowing).

#### F15. `PartialEq<&str>` on the handle silently answers `false` for interned glyphs — **S**

`grapheme.rs:430-457` compares a handle to text by resolving it without an
arena,
so `arena.insert("👨‍👩") == "👨‍👩"` is `false` — the text is equal and the handle
cannot know. The same trap applies to `PartialEq<char>` for anything interned.
No
production call site; tests that use it are testing the impl, not the module.

Proposal: delete both impls. Comparison of a cell to text is
`arena.text(glyph) == Some(grapheme)`, which is explicit about needing the
context. Keep `PartialEq` between handles (that is the diffing primitive).

#### F16. `Cluster` carries two width authorities and the encoder picks the expensive one — **M**

`Cluster` implements `UnicodeWidthStr` (`cluster.rs:212`, `width()`), *and*
`Source` (`source.rs:324`, `display_width()` → `GraphemeClassifier::str`). The
two answers differ on purpose — the classifier doc calls out SOFT HYPHEN:
"`unicode-width` calls it 1; this crate does not." `Source::display_width`'s doc
even explains the name as a workaround for the ambiguity.

Then the hot encoder resolves a cell through the arena and asks the *text* for
its width instead of reading the handle it already has:

```rust
// encoder.rs:117-129; the handle `grapheme` is right there
Some(cluster) => {
    self.write_all(cluster.as_bytes())?;
    point.x = point.x.saturating_add(cluster.display_width() as u16)
```

while ten lines below, in the `Fill` arm, the same file uses the handle instead
and says so: *"The handle's tag bits are the canonical width policy"*
(`encoder.rs:134-135`). It re-derives a number the handle already carries: a
Latin-1 table hit for ASCII cells, a full cluster walk for every interned one.

Proposal:

- `Grapheme::columns()` (crate policy, one name) and no `UnicodeWidthStr` impl —
  callers who want `unicode-width` measure `grapheme.as_str()`, visibly.
- Do not implement `Source` for the *text* type: text is not an input, and
  implementing the input trait on it is what made `cluster.display_width()` look
  like a cheap accessor. There is no production call site for a `Cluster` used
  as a source (only `sources_for_one!(…, crate::Cluster<'a>)` in
  `sources/sources.rs:187` and one test). A resolved `Grapheme` that genuinely
  needs re-interning can be handed over as `Grapheme::whole(text)` — spelled
  out,
  once.
- Fix the encoder to read `glyph.width()` (behaviour-identical when the handle
  is honest, and one trie walk cheaper).

#### F17. `Segmentation` is a public enum whose invariant is unchecked — **M** (security)

`sources/segmentation.rs:33`:

```rust
pub enum Segmentation<'a> {
    Ascii(&'a str, usize, usize),
    Unicode(unicode_segmentation::Graphemes<'a>),
}
```

The `Ascii` variant is constructible with an arbitrary `front..back`, and
`next()` indexes with `get_unchecked` (`segmentation.rs:63`, `:81`). Reproduced:

```rust
let mut it = Segmentation::Ascii("ab", 0, 100);
it.next(); it.next(); it.next();
// debug: panics on the internal debug_assert; release: UB from safe code
```

Proposal: make `Segmentation` an opaque struct over a private enum
(`Clusters<'a>`), keep `new`/`size_hint`/`FusedIterator`/`DoubleEndedIterator`,
and add `unsafe { }`-documented accessors only if a real caller needs them. This
also removes the `matches!(Segmentation::new(t), Segmentation::Ascii { .. })`
test shape (`segmentation.rs:340`), whose variant pattern comment is the only
place the representation leaks.

#### F18. A glyph from arena A passes through arena B unchanged — **M**

`impl Source for Grapheme` returns the handle regardless of context
(`source.rs:317-323`), and every sink trusts it:
`BufferSurface::put` calls `self.arena.insert(source)` (`buffer_surface.rs:53`),
which forwards to `Source::extended` → `Ok(*self)`. A `Glyphs` minted against
arena A and handed to a surface bound to arena B therefore stores slots that B
will resolve to garbage or nothing. In safe code.

The handle docs accept this ("Handles carry no arena provenance… This is fine
for
one arena per process, which is the design", `grapheme.rs:37-39`) — but the
design in the crate is *not* one arena per process: `Renderer` owns one
(`renderer.rs:14`), paint surfaces borrow one (`BufferSurface`,
`CommandSurface`),
tests create their own, and `Buffer` has none. So the documented precondition is
not the one the architecture enforces.

Proposal: pick one owner and say it in one place (see §6 D1). The minimum is
`Sources::with_arena()` as the only supported way to attach a context, a module
doc paragraph naming the single-arena rule, and a `debug_assert` in
`Arena::intern` that a passed handle is `is_scalar() || self.holds(glyph)` —
cheap in debug, and it turns a silent corruption into a test failure.

#### F19. Dead and never-called public API — **S**

Counted call sites outside the module:

| Item                                                      | Call sites                                   | Disposition                                                              |
|-----------------------------------------------------------|----------------------------------------------|--------------------------------------------------------------------------|
| `Grapheme::EMPTY`                                         | 0                                            | rename `Glyph::BLANK`                                                    |
| `Cluster::SPACE`, `Cluster::REPLACEMENT`                  | 0                                            | delete (`Grapheme::whole(" ")`)                                          |
| `Cluster::is_inline`                                      | 0                                            | delete                                                                   |
| `Grapheme::{to_bits, from_raw_parts}`                     | 0                                            | seal (F14)                                                               |
| `Grapheme`: `PartialEq<&str>`, `PartialEq<char>`          | 0                                            | delete (F15)                                                             |
| `GraphemeContext::get_or`                                 | 1 (debug)                                    | keep, rename `text_or`                                                   |
| `GraphemeContextMutExt::try_insert_all`                   | 0                                            | delete                                                                   |
| `Arena::{EMPTY, with_capacity, count, iter, MAX_SLOTS}`   | 0                                            | `EMPTY` delete; `count`→`memory_used`; keep `iter` for debug/persistence |
| `Sources::try_graphemes`, `TryGraphemes::inline/extended` | 0                                            | redundant with `.fallible()`; keep one spelling, not both                |
| `Null`                                                    | 0                                            | rename `NoArena` (F5)                                                    |
| `GraphemeSegmentation::segment`                           | 0 (tests only)                               | rename `clusters()` (F6)                                                 |
| `Segmentation`                                            | 0 named; only reached via `Sources for &str` | rename `Clusters`, seal (F17)                                            |
| `Cell::{is_extended, is_inline}`                          | 0                                            | delete (they exist only to forward F2's bad names)                       |
| `Cell::from_ascii`                                        | 0                                            | delete or wire into `Cell::EMPTY`                                        |

Around **two dozen public items with no caller**. Deleting them is the cheapest
part of
this refactor and removes most of the "which one do I use" question.

#### F20. Documentation is 21% of the module and much of it is archaeology — **M**

863 `///` lines against 2,070 code lines, and a large share is *history*: "an
earlier design had a free list", "measured: 1.31µs → 133ns", "this used to make
five lookups unconditionally", "the predecessor was a `Source` trait". That
history is valuable — it is why the code is shaped this way — but it belongs in
`notes/`, not between the reader and the signature. The cost is visible as
drift: the module still names five things that no longer exist (`Via`/`ViaText`/
`ViaIterator`, `sources/segmentation.rs:240-262`;
`AsSource::class`, `sources/source.rs:285`; `set_text`, `buffer/buffer.rs:464`),
and `GraphemeContextExt` is aliased to `GraphemeContextMutExt` in one doc link
(`arena.rs:149`) because the trait was renamed under it.

Proposal, following the ratatui docs convention:

- Every public type: one-line summary, `# Invariants` (what is frozen and why),
  `# Examples` (a doctest, not a paragraph), `# See also`.
- Move the measured-history paragraphs to `notes/grapheme.md` and link it once
  from `mod.rs`.
- `mod.rs` carries the pipeline diagram, the vocabulary table and a
  "three doors" table (§4.4) — the three things a new contributor needs before
  reading any item doc.
- Doc links are checked: `cargo doc` must be warning-free for this module. It
  passes today only because the five stale references above are written as plain
  code spans instead of intra-doc links — turn them into links and they warn.

### 3.4 Sharp edges that are not naming

| # | Edge                                                                                                                                                                                              | Where                                  | Fix                                                                                                                                                                                                                             |
|---|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|----------------------------------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| 1 | `Cell::new("e\u{0301}")` panics                                                                                                                                                                   | `cell.rs:60`                           | `Cell::new(Glyph)` should be the constructor; the `impl Source` convenience belongs behind `Cell::from_grapheme` + `Cell::from_char`, or a `try_` spelling                                                                      |
| 2 | `buffer.line(y, "👨‍👩", None)` silently draws U+FFFD                                                                                                                                                | `cells.rs:46` via `Sources::graphemes` | state the lossy default at each sink (`write` doc + one doctest), or give the sink a debug-only counter that asserts nothing was substituted                                                                                    |
| 3 | `Grapheme::EMPTY` (`'\0'`, class `Whitespace`) and `Cluster::EMPTY` (no bytes) both answer `is_empty()` with different meanings; `from_char('\0').is_empty()` is `true` while its text is one NUL | `grapheme.rs:233`, `cluster.rs:128`    | rename handle side to `is_blank()` (payload == 0), keep `Grapheme::is_empty()` = no bytes                                                                                                                                       |
| 4 | `Arena: PartialEq` compares content, not identity; two equal arenas hold handles that are interchangeable — two *un*equal ones silently do not                                                    | `arena.rs:36`                          | drop `PartialEq`; if a test needs it, compare `iter().collect::<Vec<_>>()`                                                                                                                                                      |
| 5 | Controls are dropped inside the iterator, after minting, so `Sources::graphemes()` cannot be used for faithful iteration and `size_hint`'s lower bound is 0                                       | `graphemes.rs:121`                     | keep the skip (it is the cheap order — the tag bit is already paid for) but expose the iterator's policy in its name/doc, and offer `.unfiltered()`; move the skip into `Columns` once F9 lands so there is one filter, not two |

---

## 4. Target design

### 4.1 Vocabulary

| Noun               | Name                               | Kind                                |
|--------------------|------------------------------------|-------------------------------------|
| handle             | `Glyph`                            | 4-byte `Copy` struct                |
| resolved text      | `Grapheme<'a>`                     | 16-byte `Copy` struct               |
| class tag          | `Class`                            | `repr(u8)` enum, 6 of 8             |
| width + class pair | `Metrics`                          | 2-byte `Copy` struct                |
| one input          | `Source`                           | trait, 1 required method            |
| many inputs        | `Sources`                          | trait, 1 associated type + 1 method |
| iterator wrapper   | `Sourced<I>`                       | tuple struct                        |
| segmentation       | `Clusters<'a>`                     | opaque struct                       |
| minting iterator   | `Glyphs<I, C>` / `TryGlyphs<I, C>` | structs                             |
| intern table       | `Arena`                            | struct                              |
| read / write seam  | `Lookup` / `Intern`                | traits                              |
| no arena           | `NoArena`                          | unit struct                         |
| failure            | `InternError`                      | enum, 2 variants                    |
| classification     | `classify`                         | module, 3 functions                 |

Everything else in §3 disappears.

### 4.2 Surface sketch

```rust
// glyph.rs
#[repr(transparent)]
pub struct Glyph(u32);            // 4 B, layout frozen

impl Glyph {
    pub const SPACE: Self;
    pub const CONTINUATION: Self;
    pub const REPLACEMENT: Self;
    pub const BLANK: Self;
    pub const MAX_INLINE_BYTES: usize = 4;

    // mint — the exact doors, plus the four std conversions
    pub const fn from_ascii(b: u8) -> Self;            // panics, const
    pub fn new(source: impl Source) -> Self;           // panics: needs an arena
    pub fn try_new(source: impl Source) -> Option<Self>;
    // + impl From<char>, From<u8>, TryFrom<&str>, FromStr

    // read — const, context-free
    pub const fn width(self) -> u8;                    // 0..=2
    pub const fn cells(self) -> u8;                    // max(1, width)
    pub const fn class(self) -> Class;
    pub const fn is_scalar(self) -> bool;
    pub const fn is_interned(self) -> bool;
    pub const fn is_blank(self) -> bool;               // payload == 0
    pub const fn is_continuation(self) -> bool;
    pub const fn is_control(self) -> bool;
    pub const fn is_whitespace(self) -> bool;
    pub const fn char(self) -> Option<char>;
    pub const fn slot(self) -> Option<u32>;
    pub const fn text(self) -> Option<Grapheme<'static>>;   // inline only
    pub fn text_or<'a>(self, default: impl Into<Grapheme<'a>>) -> Grapheme<'a>;

    // wire form
    pub const fn to_u32(self) -> u32;
    pub const fn from_u32(bits: u32) -> Self;
}

// grapheme.rs
pub struct Grapheme<'a>(Repr<'a>);                     // 16 B
impl Grapheme<'a> {
    pub fn whole(text: &'a str) -> Self;               // "all of this is one cluster"
    pub const fn as_str(&self) -> &'a str;
    pub const fn as_bytes(&self) -> &'a [u8];
    pub const fn len(&self) -> usize;
    pub const fn is_empty(&self) -> bool;
    pub const fn base(&self) -> Option<char>;
}

// classify.rs
pub struct Metrics {
    pub width: u8,
    pub class: Class
}
pub fn of_char(c: char) -> Metrics;
pub fn of_text(s: &str) -> Metrics;
pub const fn ascii(b: u8) -> Metrics;

// intern.rs
pub trait Intern {
    fn intern(&mut self, text: &str) -> Result<Glyph, InternError>;
    fn insert(&mut self, source: impl Source) -> Result<Glyph, InternError>
    where
        Self: Sized;
}
pub trait Lookup {
    fn text(&self, glyph: Glyph) -> Option<Grapheme<'_>>;
    fn text_or<'a>(&'a self, glyph: Glyph, default: &'a str) -> Grapheme<'a> { .. }
    fn holds(&self, glyph: Glyph) -> bool { .. }
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool { .. }
}

// sources.rs
pub trait Sources {
    type Iter: Iterator<Item: Source>;
    fn into_sources(self) -> Self::Iter;
    fn glyphs(self) -> Glyphs<Self::Iter> where
        Self: Sized
    { .. }
    fn try_glyphs(self) -> TryGlyphs<Self::Iter> where
        Self: Sized
    { .. }
    fn with_arena<A: Intern>(self, arena: A) -> Glyphs<Self::Iter, A> where
        Self: Sized
    { .. }
}
```

`#[diagnostic::on_unimplemented]` on `Source` and `Sources`, because the one
remaining cliff is "why does `"ab".chars().rev()` not work?" — the note should
say `Sourced(iter)`.

### 4.3 Structure and ownership

```
src/text/{mod,glyph,grapheme,class,classify,error,source,sources,clusters,glyphs,intern,arena}.rs
src/buffer/cell/{cell,cells,columns}.rs        ← Columns was Flatten
```

`Cell { glyph: Glyph, style: Style }`, still 16 B.

### 4.4 The three doors

| You have                 | You want                 | Call                       |
|--------------------------|--------------------------|----------------------------|
| `char`                   | a glyph                  | `Glyph::from(c)`           |
| `&str`, maybe one scalar | a glyph or `None`        | `Glyph::try_from(s)`       |
| any source, no arena     | a glyph, exact or panic  | `Glyph::new(s)`            |
| any source + arena       | a glyph or `InternError` | `arena.intern(s)`          |
| sources                  | glyphs, best-effort      | `s.glyphs()`               |
| sources + arena          | glyphs, interned         | `s.with_arena(&mut arena)` |
| sources                  | glyphs or errors         | `s.try_glyphs()`           |
| a cell                   | its text                 | `arena.text(cell.glyph)`   |
| a handle, no arena       | inline text or `None`    | `glyph.text()`             |

### 4.5 Before / after

```rust
// draw text that may need an arena
buf.line(0, Graphemes::extended("héllo 👨‍👩", &mut arena), None);   // today
buf.line(0, "héllo 👨‍👩".with_arena(&mut arena), None);            // proposed

// one handle
arena.insert("e\u{0301}");                                       // today (lossy)
arena.try_insert("e\u{0301}")?;                                  // today (Result)
Grapheme::try_extended("e\u{0301}", &mut arena)?;                // today (same thing)
arena.intern("e\u{0301}")?;                                      // proposed

// read a cell
arena.get(cell.grapheme).unwrap()                                // today
arena.text(cell.glyph).unwrap()                                  // proposed

// iterate
"ab".graphemes().count()                                         // today
"ab".glyphs().count()                                            // proposed
Sourced("ab".chars().rev()).graphemes()                          // today
Sourced("ab".chars().rev()).glyphs()                             // proposed

// segment without minting
"ab".segment()                                                   // today
"ab".clusters()                                                  // proposed
```

---

## 5. Migration

| Phase | What                                                                                                                                                                                                          | Effort | Risk                                 |
|-------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------|--------------------------------------|
| 0     | Freeze the oracle tests; add `notes/grapheme.md` with the measured-history prose moved out of `///`                                                                                                           | S      | none                                 |
| 1     | Long-name renames (`Graphemes`, `TryGraphemes`, `GraphemeCategory`, `GraphemeClassifier`→module, `GraphemeContext*`, `GraphemeError`) + method renames (`width`, `cells`, `class`, `text`, `slot`, `char`)    | M      | low — compile-error driven           |
| 2     | `Grapheme` → `Glyph`, then `Cluster` → `Grapheme` (two commits, in that order)                                                                                                                                | M      | low, but grep for `Cluster` in prose |
| 3     | Structural move to `../src/grapheme`, explicit re-exports, `Flatten` → `buffer/cell/columns.rs`                                                                                                               | M      | low                                  |
| 4     | Trait collapse: `Intern`/`Lookup`, delete `GraphemeContextMutExt`, `Source` → 1 required method, `NoArena`                                                                                                    | L      | medium — touches every sink          |
| 5     | Constructor collapse: `.glyphs()` / `.with_arena()`; delete the twelve `inline`/`extended` spellings on `Grapheme`, `Source` and `Graphemes`; `TryFrom`/`FromStr` only; `Option`-based routing; `InternError` | M      | medium                               |
| 6     | Seal raw bits; delete dead API (§F19); seal `Segmentation`; delete `PartialEq<&str>`                                                                                                                          | S      | low                                  |
| 7     | Docs rewrite + `cargo doc` clean for the module                                                                                                                                                               | M      | none                                 |

Verification per phase: `cargo test --lib` (77 tests must stay green, renamed
not
deleted), `cargo clippy --all`, `cargo doc` with zero warnings for `text::*`,
and `cargo bench --bench graphemes -- --quick` for `classify`, `mint`,
`intern_dedup_hit`, `get_extended`. The renames are free; phase 4/5 must not
move
those four numbers by more than noise.

Estimated final diff: **−800 to −1,200 lines net**. Public items go from 12
types + 6 traits + ~90 methods to 11 types + 4 traits + ~60 methods (plus one
`classify` module); `Flatten` leaves the module entirely.

---

## 6. Decisions I need from you

**D1. Who owns the arena?**
(a) *Sources carry it* (today, + suffix sugar) — sinks stay arena-free, which is
the module's best property; the cost is the F18 provenance hazard. (b) *Sinks
own it* — `Buffer`/`Cells` writers take `&mut Arena` explicitly; one
owner, provable, but `buffer.line(y, "👨‍👩", style)` becomes a 4-argument call.
(c) *Process-global* — the handle doc already claims this; it would delete
`Intern`/`Lookup`/`NoArena`/the type parameter entirely, at the cost of a lock
or TLS on the two hottest paths in the crate.
Recommendation: (a) with `with_arena` as sugar, plus the debug assertion in
`Arena::intern` from F18.

**D2. Handle and text names.** `Glyph`/`Grapheme` as proposed, or keep
`Grapheme`/`Cluster` and pay for less churn? The value of the swap is that the
public vocabulary matches every other crate and every Unicode doc the code
cites.
Recommendation: swap.

**D3. Control filtering.** Inside `glyphs()` (today: cheap, implicit) or at the
sink (faithful iterator, one more thing to remember)? Recommendation: keep the
skip, expose `.unfiltered()`, and move the *only* filter into `Columns` so the
two sinks cannot diverge.

**D4. `Continuation` in `Class`.** Keep the sentinel in the class tag (frozen
layout, one enum to learn) or split it off into a flag if the layout is ever
revisited? Recommendation: keep, document as "the one non-content class".

**D5. `Source` trait vs `Symbol` enum.** The enum (`Char | Ascii | Text |
Glyph`) is what `source.rs`'s own doc describes and would put policy in exactly
one `match`; the trait keeps owned-`String` sources and `impl Source for &S`.
Recommendation: trait now (F13's 1-method form), enum if owned-`String` sources
can be dropped — that is one test call site.

**D6. Is the `const` experiment load-bearing here?** `Cluster::from_char` is a
55-line hand-written UTF-8 encoder preserving `const`, and `derive_const`/
`const impl` run through the module. No const *caller* exists:
`Cell::from_ascii`
has 0 call sites, and nothing const-evaluates `Arena::get`. If the experiment is
not paying rent in this module, that is ~70 lines and a 1.1M-iteration test
deleted. Recommendation: drop it here, keep it where it is used.

---

## 7. Non-goals

- No change to the 32-bit layout, the arena's append-only policy, the
  classifier's
  ordering, or the ASCII segmentation strategy.
- No new dependency. If anything, F4 reduces `icu_properties` exposure.
- No behaviour change except: `Segmentation`'s constructor validity (F17),
  `PartialEq<&str>` removal (F15), and the encoder reading width from the handle
  (F16). The first two have no callers; the third is behaviour-identical for
  honest handles.
- Not proposing to make `Cell` bigger, or to store text in cells. The 4-byte
  handle is the point.

---

## 8. Deviations from this document, as implemented

| Item    | Planned                               | Landed                                                                           | Why                                                                                                                                           |
|---------|---------------------------------------|----------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------------------------------------------|
| F10     | `Intern::insert`                      | `Intern::mint`                                                                   | `Arena` needs a lossy inherent `insert` (the paint path); two `insert` spellings on the same receiver made the inherent silently win          |
| F11     | `InternError { TooLong, Full }`       | `{ NeedsArena, TooLong, Full }`                                                  | [`NoArena`](crate::NoArena) must return *something* from `intern`; the hot path never matches on it                                           |
| F12     | trait methods are the only definition | inherent `Arena::{text, text_or, holds, len}` are canonical, trait impls forward | reading a cell's text should not need a trait import; one implementation either way                                                           |
| F13     | 1 required method, no overrides       | `try_glyph` overridden for `char` and `u8`                                       | the derived path encodes a char to UTF-8 and immediately re-decodes it: 430ps vs 220ps per classification                                     |
| §3.4 #3 | rename handle side to `is_blank`      | `Glyph::is_blank` (payload) **and** `Cell::is_vacant` (class)                    | `Cell::is_blank` meant "paints nothing", a different question; two `is_blank`s a type apart invited the exact confusion the finding was about |
| F19     | `Cell::from_ascii` delete-or-wire     | deleted                                                                          | zero call sites                                                                                                                               |
