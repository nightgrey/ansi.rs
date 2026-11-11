//! The sans-io core: everything about turning bytes into events that needs no
//! file descriptors, no clock reads and no blocking. Time is passed in.
//!
//! Drivers (blocking or async) do exactly four things:
//!   1. `feed` bytes when the tty is readable,
//!   2. `push` out-of-band events (resize),
//!   3. `pop` events,
//!   4. sleep until `deadline()`, then call `expire`.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ansi::{Decoder, Event};

pub(crate) const DEFAULT_GRACE: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub(crate) struct Core {
    pub decoder: Decoder,
    pub queue: VecDeque<Event>,
    /// When the decoder last received bytes and is still holding an
    /// ambiguous prefix (lone ESC, partial CSI, ...).
    pub pending: Option<Instant>,
    /// How long the decoder may sit on that prefix with *no further input*
    /// before it is decoded as-is.
    pub grace: Duration,
}

impl Core {
    const DEFAULT_GRACE: Duration = Duration::from_millis(100);
    pub(crate) fn new(grace: Duration) -> Self {
        Self {
            decoder: Decoder::new(),
            queue: VecDeque::new(),
            pending: None,
            grace,
        }
    }

    pub(crate) fn set_grace(&mut self, duration: Duration) {
        self.grace = duration;
    }

    /// New bytes arrived at `now`. The clock restarts for whatever is *still*
    /// ambiguous: it measures silence, not the age of the first byte.
    pub(crate) fn feed(&mut self, bytes: &[u8], now: Instant) {
        self.decoder.feed(bytes);
        self.decoder.drain_into(&mut self.queue);
        self.pending = self.decoder.has_pending().then_some(now);
    }

    /// Queue an event that did not come from the byte stream.
    pub(crate) fn push_back(&mut self, event: Event) {
        self.queue.push_back(event);
    }

    pub(crate) fn pop_front(&mut self) -> Option<Event> {
        self.queue.pop_front()
    }

    pub(crate) fn push_front(&mut self, event: Event) {
        self.queue.push_front(event)
    }

    pub(crate) fn extend_front<I: IntoIterator<Item = Event>>(&mut self, events: I)
    where
        <I as IntoIterator>::IntoIter: DoubleEndedIterator,
    {
        self.queue.extend_front(events.into_iter().rev());
    }

    /// When the driver must call [`flush_pending_at`](Self::flush_pending_at),
    /// if ever. `None` means "no deadline"; callers combine it with their own
    /// deadline through [`earliest`](super::earliest).
    pub(crate) fn grace_end(&self) -> Option<Instant> {
        self.pending.map(|t| t + self.grace)
    }

    /// Decode whatever is pending as-is, if its deadline has passed.
    /// Returns true if it fired.
    pub(crate) fn flush_pending(&mut self) -> bool {
        self.flush_pending_at(Instant::now())
    }

    pub(crate) fn flush_pending_at(&mut self, now: Instant) -> bool {
        if self.grace_end().is_some_and(|d| now >= d) {
            self.flush();
            true
        } else {
            false
        }
    }
    /// Decode whatever is pending as-is, unconditionally (e.g. at EOF).
    pub(crate) fn flush(&mut self) {
        self.decoder.flush_into(&mut self.queue);
        self.pending = None;
    }

    pub(crate) fn events(&self) -> &VecDeque<Event> {
        &self.queue
    }
}

impl Default for Core {
    fn default() -> Self {
        Core::new(Core::DEFAULT_GRACE)
    }
}
#[cfg(test)]
mod tests {
    //! No ptys, no sleeping: time is just a number we pass in.

    use super::*;
    use serial_test::serial;

    const T: Duration = Duration::from_millis(25);

    fn ms(base: Instant, n: u64) -> Instant {
        base + Duration::from_millis(n)
    }

    #[test]
    #[serial]
    fn complete_input_has_no_deadline() {
        let mut c = Core::new(T);
        c.feed(b"a", Instant::now());
        assert!(c.pop_front().is_some());
        assert_eq!(c.grace_end(), None);
    }

    #[test]
    #[serial]
    fn lone_esc_waits_then_flushes() {
        let (mut c, t0) = (Core::new(T), Instant::now());
        c.feed(b"\x1b", t0);
        assert!(c.pop_front().is_none());
        assert_eq!(c.grace_end(), Some(ms(t0, 25)));

        assert!(!c.flush_pending_at(ms(t0, 24)));
        assert!(c.pop_front().is_none());

        assert!(c.flush_pending_at(ms(t0, 25)));
        assert!(c.pop_front().is_some());
        assert_eq!(c.grace_end(), None);
    }

    #[test]
    #[serial]
    fn completing_the_sequence_cancels_the_deadline() {
        let (mut c, t0) = (Core::new(T), Instant::now());
        c.feed(b"\x1b", t0);
        c.feed(b"[A", ms(t0, 10));
        assert!(c.pop_front().is_some());
        assert!(c.pop_front().is_none());
        assert_eq!(c.grace_end(), None);
    }

    #[test]
    #[serial]
    fn timer_restarts_on_new_ambiguity() {
        // The stale-timer bug: ESC pending at t0, then `[A ESC` at t0+15
        // completes one sequence and starts a fresh ambiguity. The deadline
        // must be measured from t0+15, not t0.
        let (mut c, t0) = (Core::new(T), Instant::now());
        c.feed(b"\x1b", t0);
        c.feed(b"[A\x1b", ms(t0, 15));
        assert!(c.pop_front().is_some()); // the completed sequence
        assert!(c.pop_front().is_none());
        assert_eq!(c.grace_end(), Some(ms(t0, 40)));
        assert!(!c.flush_pending_at(ms(t0, 25)));
    }

    #[test]
    #[serial]
    fn slow_partial_sequence_keeps_extending() {
        // `ESC [` then, 20ms later, `A`: still one sequence, never split.
        let (mut c, t0) = (Core::new(T), Instant::now());
        c.feed(b"\x1b[", t0);
        assert!(!c.flush_pending_at(ms(t0, 20)));
        c.feed(b"A", ms(t0, 20));
        assert!(c.pop_front().is_some());
        assert!(c.pop_front().is_none());
    }

    #[test]
    #[serial]
    fn pushed_events_do_not_touch_the_timer() {
        let (mut c, t0) = (Core::new(T), Instant::now());
        c.feed(b"\x1b", t0);
        c.push_back(Event::Resize(geometry::Size::new(80, 24)));
        assert_eq!(c.grace_end(), Some(ms(t0, 25)));
        assert!(matches!(c.pop_front(), Some(Event::Resize(_))));
    }

    #[test]
    #[serial]
    fn restore_preserves_order() {
        let (mut c, t0) = (Core::new(T), Instant::now());
        c.feed(b"abc", t0);
        let taken = vec![c.pop_front().unwrap(), c.pop_front().unwrap()];
        let copy = taken.clone();
        c.extend_front(taken);
        assert_eq!(c.pop_front(), Some(copy[0].clone()));
        assert_eq!(c.pop_front(), Some(copy[1].clone()));
        assert!(c.pop_front().is_some()); // the third
        assert!(c.pop_front().is_none());
    }
}
