# future

Deferred work from the clean-up pass (Oct 2026). Ordered roughly by
"likely to bite first". Each item names the spot so it can be found in
seconds.

## Bugs / spec conformance

- ~~**SGR 23 collision**~~ — resolved: `Attribute::UnderlineCurly` was
  removed (no standard SGR ever sets it; 23 is italic-off, so emitting it
  was actively harmful). Its builder methods and the renderer-test
  workaround went with it.
- **OSC/DCS terminator range** — `St`/`Final` accept `0x1B..=0x5C`
  (ESC through `\`). ECMA-48 string terminators are ST (`ESC \`) and, for
  some sequences, BEL/NULL/CAN/Sub — a plain mid-ASCII byte ending a
  string is not in the spec. Verify intent (this may be deliberately
  lenient for broken emitters) and either tighten or document the
  leniency at the match site.
- **`tree::Id::into(u64)` vs `into(usize)` asymmetry** —
  `../crates/utils/crates/tree/src/id.rs`: `Into<u64>` returns the raw
  slotmap ffi (version bits in the high word), `Into<usize>` returns the
  slot index only. The example that asserted `u64` round-trip failed on
  exactly this (fixed to use `index()`). Either document the u64 form
  as "the wire form, version included" on the impl, or make both
  index-only.
- **DCS prologue scan** — `../crates/ansi/src/decoder/core/scan.rs`:
  `sequence()` only stops on `Action::CsiDispatch`, which DCS never
  reaches (its table goes `DcsEntry`/`DcsParam` -> `DcsData` with
  `Action::None`). So the scan runs through the DCS payload to the ST and
  `parse_dcs` (`parse_dcs.rs:29-33`) sees `start == len`, i.e. every
  `DcsSequence.data` is empty. In streaming mode the same scan returns no
  progress at all, so a DCS reply is held until the caller flushes the
  tail. Fix: break out when the state enters `DcsData` and let
  `parse_dcs` skip the payload itself.

## Breaking API changes (need a decision, not just a patch)

- **`Color::None` ambiguity** — `../crates/ansi/src/core/color/color.rs`:
  the `MaybeConst` derive adds an associated constant `None` that shadows
  the variant, producing 4 rustdoc warnings (color.rs:12,67,95 + escape/sgr.rs:
  261). Fixing it properly means
  renaming either the variant or the derive-generated constant — a
  breaking change either way.
- **Nightly `str_internals`** — `../crates/ansi/src/lib.rs` and
  `src/lib.rs` (kosmos) both gate on an internal compiler feature (warning:
  "internal to the compiler or standard library"). Whatever it
  is used for should be replaced with a stable API, or the feature
  replaced with a manual table.

## Input listener (pending decisions)

- ~~**`EventListener` surface (step 2)**~~ — resolved: `wait` and both
  filter variants are gone. The surface is now `read` (block),
  `read_timeout(Duration) -> Option<Event>`, `try_read()`, and
  `read_matching(timeout, predicate)` (non-consuming: unmatched events stay
  queued, in order), plus `unread`/`pending`. Modelled on termwiz's
  `poll_input(Option<Duration>) -> Option<InputEvent>` — one call, one
  outcome, no bool to pair with a second call.
- ~~**One listener per process**~~ — resolved: `Session` no longer owns an
  `EventReader`; `get_cursor_position` reads the process-wide queue via
  `events::try_events()` and `EventReader::try_lock_for`, so it can neither
  steal a keystroke nor deadlock against a reader on its own thread.
- **Injecting / waking (replaces `notify`)** — `notify` was removed
  because `polling::Poller::notify` makes a wait return zero events,
  indistinguishable from a timeout, with nothing to deliver. The pattern
  that works (alacritty) is send-then-wake: `post(event)` appends to the
  queue *and* calls `poller.notify()`, so a blocked reader wakes and sees
  an ordinary event — no separate "woken" outcome to model. Under the
  current design a blocking read holds the listener lock, so this also
  needs the queue moved out from behind that lock.

## Dead code worth a delete-or-use decision

- `crates/ansi/src/core/color/parse.rs:6,27` — `ParseColorError` and
  `EncodeError` are defined but unused anywhere.
- `@RESTORE` blocks — `crates/ansi/src/decoder/decoder.rs:8-11`
  documents them; live sites in `decoder/core/parse_apc.rs:18`
  (KittyGraphics), `decoder/core/unknown.rs:12,26`. Deciding whether
  those events come back — and documenting the decision — would let the
  `#[cfg(any())]` scaffolding go.
- The `Control` enum draft removed from `crates/ansi/src/escape/control.rs`
  in commit `409769f` — recoverable via git if the idea is revived.

## Documentation backlog (module-level, deprioritized vs. item docs)

- Text engine (`../src/document`) still has thin module docs in places;
  the taffy-grid layout strategy deserves its own "how it works" section.
- The `Transition` trait and `RenderError` variants could use "when you'd
  hit this" notes.

## Housekeeping

- Commit `5e782a8`'s subject says "ten unused dependencies" but the body
  lists 11 — noted, not rewriting history.
- The root `../Cargo.toml` now excludes `crates/.claude` (a sandbox mount
  point that trips the `crates/*` glob). If the mount goes away, drop
  the exclude entry.
- `unused_crate_dependencies` reports in batches (~7 per run) — when
  trimming deps, re-run clippy until it is silent, not just once.
