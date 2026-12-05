# The text layer — design record

**Module:** `../src/grapheme` (was `src/buffer/grapheme/`)
**Review:** [`grapheme-review.md`](grapheme-review.md)
**Status:** implemented — all six decisions taken as recommended there.

This file is the *why* behind the shape. Per-item docs carry the invariants and
examples; the measurement archaeology that used to sit in `///` blocks lives
here, so rustdoc stays navigable.

---

## Decisions

| # | Question | Taken |
|---|---|---|
| D1 | Who owns the arena? | The sources carry it (`Sources::with_arena`), plus a debug provenance assert in `Arena::insert` |
| D2 | Handle / text names | `Glyph` / `Grapheme` (the ecosystem's words, swapped from the old `Grapheme` / `Cluster`) |
| D3 | Control filtering | Kept inside `Glyphs` (cheap: the class tag is already paid for); `into_sources` is the faithful tier |
| D4 | `Continuation` in `Class` | Kept in the class tag; documented as the one non-content class |
| D5 | `Source` trait vs `Symbol` enum | Trait, one required method; the enum waits on dropping owned-`String` sources |
| D6 | The `const` experiment | Dropped here: no manual UTF-8 encoder, no `derive_const`/`const impl` in this module |

## Vocabulary

| Noun | Type | Size | Role |
|---|---|---|---|
| glyph | `Glyph` | 4 B | handle a cell stores; width + class in tag bits |
| grapheme | `Grapheme` | 16 B | resolved text of one cluster |
| class | `Class` | 1 B | what a glyph is |
| metrics | `Metrics` | 2 B | width + class |
| one input | `Source` | — | single-symbol seam |
| many inputs | `Sources` | — | text-run seam |
| intern table | `Arena` | — | dedupes multi-scalar clusters |
| read / write | `Lookup` / `Intern` | — | the two halves of resolution |

## What moved where

| Before | After |
|---|---|
| `buffer/grapheme/grapheme.rs` | `text/glyph.rs` |
| `buffer/grapheme/cluster.rs` | `text/grapheme.rs` |
| `buffer/grapheme/category.rs` | `text/class.rs` + `text/classify.rs` |
| `buffer/grapheme/error.rs` | `text/error.rs` |
| `buffer/grapheme/sources/source.rs` | `text/source.rs` |
| `buffer/grapheme/sources/sources.rs` | `text/sources.rs` |
| `buffer/grapheme/sources/graphemes.rs` | `text/glyphs.rs` |
| `buffer/grapheme/sources/segmentation.rs` | `text/clusters.rs` |
| `buffer/grapheme/context/context.rs` | `text/intern.rs` |
| `buffer/grapheme/context/arena.rs` | `text/arena.rs` |
| `buffer/grapheme/context/null.rs` | `text/intern.rs` (`NoArena`) |
| `Flatten` | `buffer/cell/columns.rs` (`Columns`) |

## Invariants, restated

1. **Glyph equality is text equality.** A scalar never spends an arena slot,
   whichever door it came in through, because cell diffing compares `u32`s.
2. **Width and class are frozen at mint time.** They live in the tag bits;
   changing classification means rebuilding every arena and buffer.
3. **No arena provenance in a handle.** All 32 bits are used. One arena per
   renderer; `Arena::insert` asserts it in debug builds.
4. **Segmentation is not validated by the text layer.** `Grapheme::whole("ab")`
   means "these two scalars are one glyph". `AsClusters` is the boundary check.

## Measurements that shaped it

These were inline doc prose before; they are kept because each one explains a
piece of code that looks odd without it.

- **ASCII segmentation fast path** — UAX #29 costs ~10ns/byte, which was 82% of
  the text→cells stage; a 130-column ASCII row went 1.31µs → 133ns with
  one-byte-per-cluster. `\r` must send the string down the general path because
  GB3 makes CRLF a single cluster.
- **Latin-1 classification table** — removes five trie lookups from `é`, `ü`,
  `ñ`, `å`; measured 17.7ns → 0.2ns for an accented Latin character.
- **`#[inline(never)]` on `classify`'s slow paths** — inlining the cluster walk
  pushed the ASCII table lookup out of the caller (`drawing/put_ascii`
  2.92ns → 3.11ns).
- **`#[cold]` on `Arena::intern`** — 497ns cold vs 526ns plain vs 559ns
  `#[inline(never)]` against a 120-column row write. Cold is the *best* option:
  the caller must not set up a call it almost never takes.
- **`BTreeMap` over `HashMap` for the dedup index** — real sessions intern a
  handful of clusters; one `BTreeMap` node is a cache line, the hash probe plus
  hasher plumbing cost ~4–5ns more per dedup hit (`arena/intern_dedup_hit`
  12.4ns → 17.0ns).
- **Cached handle per slot** — re-minting means reclassifying; a ZWJ family
  costs ~29ns against ~12ns for the hash and compare, and every repaint re-interns
  the same clusters.
- **Current numbers** (this machine, `cargo bench --bench graphemes`):
  `handles/inlined_ascii_120` 171ns, `handles/interned_ascii_120` 195ns,
  `handles/interned_unicode` 1.75µs, `arena/intern_dedup_hit` 16.2ns,
  `arena/get_extended` 0.6ns, `arena/get_inline` 1.5ns.

The one number to watch: `arena/get_inline` is now *slower* than
`get_extended`, because resolving a scalar materialises its UTF-8 with
`char::encode_utf8` instead of the old hand-written `const` encoder. It is
1.5ns, so it was not worth keeping 55 lines of encoder plus a million-iteration
test for.
