# Review — `terminal::event_listener` + `terminal::events`

Scope: `crates/terminal/src/event_listener/{mod,listener,source,harness}.rs`,
`crates/terminal/src/events.rs`, plus the two files forced to change by the new
API (`src/lib.rs` doc row, `src/ops/tty_ops.rs`).

Baseline: 110 unit tests pass, 1 fails
(`session::tests::reverse_inverts_every_mode`,
pre-existing and unrelated). After this pass: 117 pass, same 1 failure, 7 new
tests, clippy clean, new code `rustfmt`-clean.

**Top of the list, in order** (details below):

1. Two real bugs: a first-call race that can drop keystrokes
   ([§3](#functionality--robustness)), and DECXCPR replies never being
   recognised, so `try_cursor_position` was blind on terminals that answer its
   own query ([§3](#functionality--robustness)). Both fixed.
2. The one-call filtered read (`events::try_event_for`) and a `poll` that does
   not consume ([§2](#2-the-one-easy-function)). Done.
3. The `EventReader`/`EventListener` method duplication — the one architectural
   change left, and the biggest doc-drift risk (item 9 in
   [§4](#api--architecture)).

---

## 1. Should we copy the `static Mutex<Option<_>>` + `MappedMutexGuard` pattern?

Short answer: **take three of its four ideas, keep our `EventReader` handle.**

That snippet (crossterm's `event/source` internals) gets a lot right:

| Idea                                                                        | Verdict for us                                                     |
|-----------------------------------------------------------------------------|--------------------------------------------------------------------|
| lazily construct *inside* the lock (`get_or_insert_with`)                   | **adopt** — it serialises construction for free                    |
| `MappedMutexGuard<'static, _>` so callers get `&mut EventListener` directly | **adopt**, partially — we already have `EventReaderLock: DerefMut` |
| free `poll_internal(timeout, filter)` / `read_internal(filter)`             | **adopt** — this is the "one easy function" we were missing        |
| a `static Mutex<Option<_>>` as the *only* way to reach the reader           | **reject**                                                         |

Why reject the last one:

1. **Our opening is fallible; theirs is not.** `get_or_insert_with` cannot
   return an error. Our `EventSource::try_new()` opens `/dev/tty` (or dups
   stdout), flips `O_NONBLOCK`, creates a self-pipe and registers a `SIGWINCH`
   handler — it can fail with `ENXIO`, `EMFILE`, `EIO`. Mapping a failing
   closure into `MappedMutexGuard` would have to panic or silently disable
   input. Keeping `try_events() -> io::Result<&'static EventReader>` is the
   right call.
2. **A static-only reader cannot be tested or owned.** Our tests build a pty,
   wrap it in an `EventListener` and hand it to `EventReader::with(..)`;
   `tty_ops` shares the process-wide one. A `static Mutex<Option<_>>` makes
   every test a process-global-state test (hence `harness::serial()` today).
3. **`poll_internal -> bool` throws the event away.** Callers then call
   `read_internal`, which re-locks and re-scans: two lock acquisitions and a
   TOCTOU window where another thread takes the event between them. Returning
   `Option<Event>` from one call (what `try_event_for` does) is atomic with
   respect to other threads and needs one lock.
4. The `static Mutex` saves one pointer hop versus `Arc<Mutex<_>>`. Next to a
   `poll(2)` syscall that is noise, and the `Arc` is what lets the reader be
   cloned, stored in a struct, and passed to a worker thread.

So the singleton keeps `OnceLock<EventReader>`, but the *construction* is now
serialised the way crossterm does it (lock, double-check, construct, store), and
the free functions below are the ergonomic surface people actually want.

### Why their version needs no second static, and ours did

Crossterm's reader is *only* reachable through `INTERNAL_EVENT_READER`, so that
one mutex is both the construction lock and the usage lock:
`get_or_insert_with` on the guard is the double-check, and it cannot fail, so
it needs nothing else. We return a `&'static EventReader` and our opening is
fallible, so we need an initializer that (a) runs at most once even though it
returns `Result` and (b) leaves a reference behind. That is exactly
`OnceLock::get_or_try_init` — unstable, so it needs
`#![feature(once_cell_try)]`, which this crate can take:

```rust
pub fn try_events() -> io::Result<&'static EventReader> {
    static EVENTS: OnceLock<EventReader> = OnceLock::new();

    EVENTS.get_or_try_init(EventReader::new)
}
```

Racing callers block until the first one finishes (verified: 8 threads, 1
construction), the error propagates, and a later call retries. Before that, the
same guarantee on stable cost a second `static Mutex<()>` plus a manual
double-check — that is where the version this review shipped *first* came from,
and it is what to fall back to if the feature flag has to go.

---

## 2. The one easy function

`try_event_for` is now the whole answer to "an event, matching this filter,
within this budget, with locking handled":

```rust
use terminal::events;

// Before: reach for the reader, lock it yourself, share the deadline by hand.
let events = events::events() ?;
let Some( mut guard) = events.try_lock_for(timeout.remaining_or_default()) else {
return Ok(None);
};
let reply = guard.read_matching(timeout.remaining(), is_reply) ?;

// After: one call.
let reply = events::try_event_for(Duration::from_millis(100), is_reply) ?;
```

New surface (mirrored on `EventListener`, `EventReader` and the `events`
module):

| Function              | Waits | Filter | Returns                       |
|-----------------------|-------|--------|-------------------------------|
| `read`                | ∞     | –      | `Event`                       |
| `read_timeout(d)`     | `d`   | –      | `Option<Event>`               |
| `poll(d)`             | `d`   | –      | `bool` (does **not** consume) |
| `try_read`            | 0     | –      | `Option<Event>`               |
| `read_matching(t, f)` | `t`   | yes    | `Option<Event>`               |
| `try_event_for(d, f)` | `d`   | yes    | `Option<Event>`               |
| `try_event(f)`        | 0     | yes    | `Option<Event>`               |

Rules that now hold everywhere and are worth stating in the docs:

* **one budget per call** — time spent waiting for the lock is deducted from
  the timeout, so a call never blocks longer than it asked (this was already
  true for `read`, and was open-coded in three places plus `tty_ops`;
  it is now one private `lock_for` helper);
* `read_*` may wait for the lock, `try_*` never does;
* a rejected event stays queued, in order.

### Why no `Filter` trait

The crossterm snippet has a `Filter` trait. I tried it and rejected it, with
evidence: a trait with a blanket `impl<F: Fn(&Event) -> bool> Filter for F` and
`fn try_event_for(.., filter: impl Filter)` makes **every** closure argument
require a type annotation, because `impl Filter` carries no `Fn` bound for
closure-signature inference:

```
error[E0282]: type annotations needed
   | take(|e| !e.is_empty())
   |       ^   - type must be known at this point
```

`impl FnMut(&Event) -> bool` infers fine, is strictly more permissive than the
current `Fn`-style bound, and `fn is_reply(e: &Event) -> bool` already is a
nameable filter. A trait only pays for itself when filters need to be
`dyn`-stored or composed; if we get there, the combinators should return
`impl Fn(&Event) -> bool` so this property is preserved.

---

## 3. Changes made

### Functionality / robustness

* **`try_events()` construction race (real bug).** Two threads calling it on
  first use could each build an `EventSource`; `OnceLock::get_or_init` silently
  dropped the loser. Both sources poll the same tty, so the loser could consume
  and discard bytes (dropped keystrokes at startup) and register/unregister a
  second `SIGWINCH` handler. `get_or_init`'s guarantee is "the cell ends up set
  once", not "the closure runs once" — and that closure has side effects on a
  shared stream. `try_events` is now one line,
  `EVENTS.get_or_try_init(EventReader::new)`, which serialises the racers *and*
  propagates the open error (`#![feature(once_cell_try)]` is on).
* **DECXCPR replies were never recognised (real bug, in `tty_ops`).** The query
  sends `CSI ? 6 n`, whose reply decodes to `prefix: Prefix('?')` with **two**
  parameters, but `is_cursor_position_report` required **three** for that
  prefix. `try_cursor_position` therefore only worked on terminals answering
  with a plain CPR. Fixed to two, with a regression test decoding
  `ESC [ ? 24 ; 80 R`.
* **`dbg!(event)` in `is_cursor_position_report`.** Every cursor query printed
  every event to stderr. Removed.
* `tty_ops::try_cursor_position_for` open-coded the lock-and-deadline dance;
  it now just calls `EventReader::read_matching(remaining, is_reply)`, which
  does the same thing (and charges the lock wait to the same budget).

### Performance

* `drain_queue` moved events one at a time with `pop_front` + `push`; it now
  uses one `VecDeque::drain(..n)` + `Vec::extend`, so `out` reserves its
  capacity once instead of growing per event.
* `EventReader` no longer recomputes `Instant::now`/`Timeout` per method: one
  `lock_for` helper, four call sites.

### API / ergonomics

* New `poll`, `try_event`, `try_event_for` on both `EventListener` and
  `EventReader`, and the same seven operations as free functions in
  `terminal::events` (`events::read()`, `events::read_timeout(d)`,
  `events::try_read()`, `events::poll(d)`, `events::read_matching(t, f)`,
  `events::try_event(f)`, `events::try_event_for(d, f)`), so the common case
  needs no `let events = events()` at all.
* `EventSource` is now exported. It was a `pub` type in a private module, which
  made the documented `EventListener::with(source)` seam unnameable outside the
  crate.

### Documentation / structure

* `event_listener/mod.rs` was an undocumented re-export list; it now carries the
  module overview (layers table, "one terminal one reader", filters) — the thing
  a reader of `terminal::event_listener` should see first.
* `listener.rs` intent table covers the new functions; the read functions' docs
  say what a filter does to the queue.
* `events.rs` is now the public story: "which function?" table, a frame-loop
  example, a `# Sharing` section that states the lock policy precisely.
* All new public items have `# Errors` / examples, and the examples compile
  (`no_run`) or are `ignore` where they need a live terminal.

---

## 4. Findings left open (suggested, not done)

### Performance

1. **`read_tty` zeroes a 1 KiB buffer per wake-up**
   (`let mut buf = [0; READ_CAPACITY]`)
   before up to 8 `read(2)`s. Moving the buffer into `EventSource` removes the
   memset and keeps the pages hot; the borrow needs a small
   `let Self { fd, buf, decoder, .. } = self` split. Small, but free.
2. **The queue is unbounded while a filter is pending.** `read_matching` only
   removes the match, so waiting for a cursor reply while the user holds a key
   grows `VecDeque` without limit. Either cap it (drop-oldest with a counter) or
   document that a filtered read is expected to be short-lived.
3. `VecDeque::remove` in `read_matching` is O (n) per match. Irrelevant at
   `QUEUE_CAPACITY = 32`, worth knowing if the queue grows.
4. `Poller::rearm` re-queries `supports_level()` on every wake-up; cache it in a
   `bool` at construction.

### Robustness

5. **`drain` returns `0` both for "no input" and "lock busy".** A frame
   loop cannot tell a starved reader from an idle terminal. `Option<usize>` (or
   `Err(WouldBlock)`) would say which.
6. **`EventReader::read` holds the lock until an event arrives**, so a nested
   read from an event handler on the same thread deadlocks. `try_lock_for`
   documents this but `read` does not; a sentence on `read` (and on `unread`,
   which also takes the lock) would help.
7. `session::tests::reverse_inverts_every_mode` fails on `main`:
   `Modes::reverse()` + `is_reset` disagree for `Mode::AlternateScreen`.
   Unrelated to input, but it is the one red test in the crate.
8. **`ops` and `tty` are private modules with public-facing docs.** Two
   `rustdoc` link warnings (`[fd_ops]` in `lib.rs`,
   `crate::fd_ops::CURSOR_POSITION_TIMEOUT` in `session.rs`) and the two failing
   doctests in `ops/fd_ops.rs` have the same cause: the examples say
   `terminal::ops::fd_ops::FdOps` / `terminal::tty`, but `mod ops` and `mod tty`
   are private, so only the flattened `terminal::{FdOps, TtyOps,
   CURSOR_POSITION_TIMEOUT, tty()}` paths exist. Either re-export the modules
   (`pub mod ops; pub mod tty;`) or point the docs at the flattened names — the
   crate currently fails `cargo test --doc` on this, not on input.

### API / architecture

9. **The duplicated method set is the biggest remaining smell.** `EventReader`
   re-declares all ten `EventListener` methods with `/// See [...]` docs, which
   will drift. Two ways out:
    * keep `EventListener` as the only documented surface, make the
      `EventReader`
      wrappers `#[doc(hidden)]` / inline and let `EventReaderLock`'s `Deref` be
      the documented path; or
    * go further and mirror Ratatui: one public handle (`EventReader`), one
      guard (`EventReaderLock`), and `EventListener` private except as
      `EventReaderLock`'s target. `EventListener` is only needed for the
      pty/testing seam, which `EventReader::with(EventListener::try_new()?)`
      already covers.
10. **`read_matching(impl Into<Option<Duration>>) -> Option<Event>` conflates
    two results.** With `None` it can only return `Some` (or block forever), so
    the `Option` is noise. Since `try_event_for` now owns the finite case, a
    total `event(&mut self, filter) -> io::Result<Event>` would complete the
    family and let `read_matching` become private.
11. **`try_` means two things.** `try_events`/`try_new` = fallible,
    `try_read`/`try_event` = non-blocking. It is now consistent *within* the
    read family (documented), but if we want one rule, rename the non-blocking
    ones to `poll`/`poll_event`. `poll` (already added) makes `try_read`
    arguably redundant: `poll(ZERO)` answers "anything there?" and
    `try_read` answers "give me it, maybe".
12. **`terminal::events` is both a module and a function**, which is why
    `lib.rs` needs `pub use events::{events, try_events}` and why every doc link
    has to spell the namespace. Ratatui/crossterm would name the module
    `event` (singular) and keep `terminal::events()` as the alias:
    `use terminal::event::{self, EventReader}`.

---

## 5. Naming / doc conventions (the Ratatui bar)

What was adopted here:

* **One-line summary first**, then a table of "which function do I want", then
  sections (`# Sharing`, `# Errors`, `# Panics`). Ratatui does the same with
  `# Overview` / `# Example`.
* **Link-rich prose**: every mention of another item is a link, so the docs are
  navigable.
* **Examples that are real code**: `no_run` with `# fn main() -> io::Result<()>`
  where a terminal is needed, `ignore` only for fragments.
* **Vocabulary taken from the ecosystem**: `read`, `poll`, `try_read`,
  `unread`, `pending` are what a crossterm/Ratatui user already knows; `_for`
  suffixes for "with this timeout" match the rest of this crate
  (`try_cursor_position_until`).

What I would still tighten:

* The `/// See [other method]` pattern (item 9 above) — Ratatui never documents
  the same behaviour twice; it has one type per concept.
* `listener.rs` and `source.rs` are implementation-flavoured names. If the
  module is ever renamed to `event`, the natural split is
  `event/{reader,queue,source}.rs`, with `events` holding only the overview.
* `QUEUE_CAPACITY`, `READ_CHUNKS`, `MAX_STALLS`, `SEQUENCE_GRACE` are all
  tunables with good comments but no rationale for *their values*. A sentence
  each ("8 chunks ≈ 8 KiB, enough for a paste burst without starving
  `SIGWINCH`") would match Ratatui's `const` docs.

---

## 6. Verification

```
cargo test -p terminal --lib        # 117 passed, 1 pre-existing failure
cargo test -p terminal --doc        # 9 passed, 2 pre-existing failures (fd_ops doctests)
cargo clippy -p terminal --all-targets   # clean
cargo build --workspace --examples       # clean
```

New tests cover: `try_event_for` finding a match and leaving the rest queued,
`try_event_for` timing out without consuming, `try_event` being a single poll,
a named `fn` as a filter, `poll` not consuming, and a busy reader answering
`None` within its budget instead of blocking — plus the DECXCPR regression test.
