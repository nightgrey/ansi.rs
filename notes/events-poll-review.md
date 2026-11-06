# Review — `terminal::events` poll loop

Scope: `crates/terminal/src/events/{source,reader,raw,core,lib,events}.rs`, plus
the call sites the API change forced (`ops/tty_ops.rs`, the three examples, the
crate doc example).

Baseline: `cargo test -p terminal --lib` → 121 passed, 2 failed
(`session::tests::reverse_inverts_every_mode`,
`ops::tty_ops::tests::other_sequences_are_not_cursor_reports`; both pre-existing
and unrelated to input). After this pass: same 2 failures, 8 new tests, 5 new
integration tests.

## 1. The bug that explains the CPU spike

`EventSource::poll` mixed two `Option<Duration>` values with `Option::min`:

```rust
let remaining = timeout.remaining().min(self.core.remaining_grace());
match self.source.poll(remaining)? { .. }
```

`None` is the *smallest* `Option`, so `.min(None)` is `None`. Two consequences:

| Situation                          | `remaining` | Result                                     |
|------------------------------------|-------------|--------------------------------------------|
| caller passed a timeout            | `None`      | poll blocks forever — the timeout is lost  |
| caller passed `None`, grace panics | `None`      | blocks forever — the grace deadline is lost |

`git log -p` shows the previous revision used
`Some(remaining.unwrap_or(Duration::ZERO))` instead, which inverted the failure:
a zero timeout meant "return immediately", `EventSource::poll` then re-polled in
a tight loop, and `timeout.has_elapsed()` could only stop it by burning the whole
budget at 100% CPU. **That is the high-CPU run.** The "fix" swapped a spin for a
hang; both are the same mistake — the loop's notion of "time is up" was derived
from an `Option` and re-derived on every iteration.

Measured before (via a pty probe with a CPU watchdog):

```
find(200ms, idle pty)     STILL RUNNING after 3s
try_read(idle pty)        STILL RUNNING after 3s
try_read loop at EOF      155k iterations / 200ms, 200ms CPU (= 100%)
```

After:

```
find(200ms, idle pty)     Ok(None) in 200.02ms, 0 CPU ticks
try_read(idle pty)        Ok(None) in 6.5µs
find loop at EOF          1 error, 0 iterations, 8.6µs, then the caller stops
1s of find(100ms) idling  10 iterations, 0 CPU ticks
```

## 2. What changed

* **One absolute deadline per call.** `poll`/`read`/`find` take
  `impl Into<Option<Duration>>`, turn it into `Option<Instant>` exactly once, and
  hand it to `EventSource::poll_until` and `RawEventSource::step_until`, which
  uses `Poller::wait_deadline`. The grace deadline is combined through
  `earliest()` (a real min where `None` is infinity), recomputed per iteration
  because a flush can retire it.
* **No retry at an expired deadline.** `Step::Idle` at the deadline ends the
  call; a zero-length budget buys exactly one non-blocking poll, never a loop.
* **Errors are not swallowed.** `read`/`find`/`try_read`/`try_find` on
  `EventReader`, `EventSource` and the `events` free functions now return
  `io::Result<Option<Event>>`. A dead source used to return `None` forever,
  which turns the canonical `loop { if find(..).is_some() { .. } }` into the
  100% CPU loop above. (`drain` still ends instead of reporting: an iterator
  cannot.)
* **Skipped events are restored on the error path too.** `?` on the source used
  to skip `extend_front`, so rejected events stayed in `skipped` and were
  replayed out of order by a later call.
* **The descriptor is non-blocking.** `read_complete` had an `EAGAIN` arm that
  could never run: the fd was blocking, and a wake whose byte was consumed by
  another handle on the same description blocked the thread past any deadline.
  `try_new` now opens `/dev/tty` itself and sets `O_NONBLOCK | O_CLOEXEC`; the
  `stdout` fallback path shares its description with `stdout`, so it is left
  alone. This also explains why the pty-based unit tests hung when run without
  `--test-threads=1`: every test shares the process-wide pty, so one test's
  reader can steal another's byte and leave it blocked in `read`. All event
  tests are `#[serial]` now (SIGWINCH is process-global, so they already had to
  be).
* **`Timeout` is gone from the hot path** (still used by `tty_ops`). One clock
  read per iteration instead of `Instant::now()` in `remaining`, `has_elapsed`
  and `feed`.

## 3. Notes on the crossterm shape

crossterm's `poll` loop is the same idea — buffered events first, then
`try_read(leftover)`, keep non-matching events in `skipped_events`, put them back
at the end — and our `poll_until` is now structurally the same. Two deliberate
differences:

* crossterm recomputes `leftover` from its `PollTimeout` on each iteration and
  checks `poll_timeout.elapsed()`; both are absolute-deadline arithmetic done
  per iteration. Passing the `Instant` down lets `polling` do the conversion and
  removes a whole class of "which clock is authoritative" bugs.
* crossterm's `try_read` takes the filter, so the `skipped` vector is a
  short-lived field there; we keep `skipped` on the source and empty it at the
  end of every call, which is equivalent (bounded by the events seen during one
  call).

Also worth keeping: the "snapshot the queue, decode pending as-is after `grace`"
layer (`core.rs`) has no crossterm equivalent and is what makes a lone `ESC`
decodable at all. It just needs to be a *deadline source* like any other, not a
special case in the timeout math.

## 4. Left open

1. **One `read(2)` per wake.** `step_until` reads at most 4 KiB, so a paste pays
   one `epoll_wait` + `timerfd_settime` + two `epoll_ctl` per 4 KiB. Reading
   until `EAGAIN` is now possible (the fd is non-blocking) and would need a
   scratch buffer on `RawEventSource` because `Step::Bytes` borrows `buf`.
2. **`poller.wait` can return 0 without waiting** when another thread is inside
   `wait_impl` (`polling` uses `try_lock`). Unreachable here (`EventSource` is
   behind a `Mutex`, and the `Waker` only calls `notify`), but if a second
   driver ever polls the same `Poller`, the loop would spin until its deadline.
3. **Nested reads deadlock.** `read`/`find` hold the `parking_lot` mutex while
   blocked, and `try_read` also locks. Documented on `EventReader` now; a
   `try_lock`-based `try_read` would actually honour the name.
4. `EventReader::lock` hands out the guard, so callers can still bypass every
   deadline discipline above. Nothing in-tree uses it.
5. `Signals::drain` reads 64 bytes per `SIGWINCH` burst; a resize storm
   (`SIGWINCH` per frame, e.g. while dragging a window edge) coalesces into one
   `Resize`, which is the right policy, but the `tcgetwinsize` call then happens
   on the caller's thread in the middle of `step_until`.
6. `notes/event-listener-review.md` describes an API (`read_matching`,
   `try_event_for`, `read_timeout`) that this tree does not have; the names here
   are `poll`/`read`/`try_read`/`find`/`try_find`. The two should be reconciled
   before the docs are written.
