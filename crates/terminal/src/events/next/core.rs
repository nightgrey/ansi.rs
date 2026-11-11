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
    decoder: Decoder,
    queue: VecDeque<Event>,
    scratch: Vec<Event>,
    /// When the decoder last received bytes and is still holding an
    /// ambiguous prefix (lone ESC, partial CSI, ...).
    pending: Option<Instant>,
    eof: bool
}

impl Core {
    const GRACE: Duration = Duration::from_millis(25);
    const MAX: usize = 256;

    pub(crate) fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            queue: VecDeque::new(),
            scratch: vec![],
            pending: None,
            eof: false
        }
    }

    pub(crate) fn feed(&mut self, bytes: &[u8], now: Instant) {
        self.decoder.feed_with(bytes, |event| Self::push_into(&mut self.queue, event));
        self.pending = self.decoder.has_pending().then_some(now);
    }

    pub(crate) fn push_into(queue: &mut VecDeque<Event>, event: Event) {
        match &event {
            // Resize is idempotent state: only the latest matters.
            Event::Resize(_) => {
                if let Some(slot) = queue.iter_mut().rev().find(|x| matches!(x, Event::Resize(_))) {
                    *slot = event;
                    return;
                }
            }
            // // Consecutive motion with the same buttons/modifiers collapses.
            // // (Scroll: sum the deltas instead, if you want exactness.)
            // @TODO: is_motion/same_mods
            // _ if is_motion(&event) => {
            //     if let Some(last) = queue.back_mut() {
            //         if is_motion(last) && same_mods(last, &event) { *last = event; return; }
            //     }
            // }
            _ => {}
        }
        if queue.len() >= Self::MAX {
            // Shed the oldest droppable event. Keys and paste are never dropped,
            // so the queue may exceed `max` if it holds nothing but those.
            // @TODO: is_droppable
            // if let Some(i) = queue.iter().position(is_droppable) { queue.remove(i); }
        }
        queue.push_back(event);
    }

    pub(crate) fn push(&mut self, event: Event) {
        Self::push_into(&mut self.queue, event)
    }

    pub(crate) fn take_first(&mut self, f: &mut impl FnMut(&Event) -> bool) -> Option<Event> {
        let i = self.queue.iter().position(|e| f(e))?;
        self.queue.remove(i)
    }

    pub(crate) fn pop_front(&mut self) -> Option<Event> {
        self.queue.pop_front()
    }

    pub(crate) fn contains(&self, f: &mut impl FnMut(&Event) -> bool) -> bool {
        self.queue.iter().any(|e| f(e))
    }

    /// Decode whatever is pending as-is, unconditionally (e.g. at EOF).
    pub(crate) fn flush(&mut self) {
        self.decoder.flush_with(|event| Self::push_into(&mut self.queue, event));
        self.pending = None;
    }

    pub(crate) fn grace_end(&self) -> Option<Instant> {
        self.pending.map(|t| t + Self::GRACE)
    }

    pub(crate) fn flush_pending_at(&mut self, now: Instant) -> bool {
        if self.grace_end().is_some_and(|d| now >= d) {
            self.flush();
            true
        } else {
            false
        }
    }
    pub(crate) fn finish(&mut self) { self.flush(); self.eof = true; }

}

impl Default for Core {
    fn default() -> Self {
        Core::new()
    }
}
#[cfg(test)]
mod tests {
    //! No ptys, no sleeping: time is just a number we pass in.

    use super::*;
    use serial_test::serial;
    use ansi::{Event, Key, KeyEvent};

    fn ms(base: Instant, n: u64) -> Instant {
        base + Duration::from_millis(n)
    }
    #[test]
    fn partial_csi_flushes_as_esc_then_text() {
        let (mut c, t0) = (Core::new(), Instant::now());
        c.feed(b"\x1b[", t0);
        assert!(c.pop_front().is_none());
        assert!(c.flush_pending_at(ms(t0, 25)));
        assert_eq!(c.pop_front(), Some(Key::Escape.into()));
        assert_eq!(c.pop_front(), Some(Key::Char('[').into()));
        assert!(c.pop_front().is_none());
        assert_eq!(c.grace_end(), None);        // carry really is empty
    }
    #[test]
    #[serial]
    fn complete_input_has_no_deadline() {
        let mut c = Core::new();
        c.feed(b"a", Instant::now());
        assert!(c.pop_front().is_some());
        assert_eq!(c.grace_end(), None);
    }

    #[test]
    #[serial]
    fn lone_esc_waits_then_flushes() {
        let (mut c, t0) = (Core::new(), Instant::now());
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
        let (mut c, t0) = (Core::new(), Instant::now());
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
        let (mut c, t0) = (Core::new(), Instant::now());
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
        let (mut c, t0) = (Core::new(), Instant::now());
        c.feed(b"\x1b[", t0);
        assert!(!c.flush_pending_at(ms(t0, 20)));
        c.feed(b"A", ms(t0, 20));
        assert!(c.pop_front().is_some());
        assert!(c.pop_front().is_none());
    }

    #[test]
    #[serial]
    fn pushed_events_do_not_touch_the_timer() {
        let (mut c, t0) = (Core::new(), Instant::now());
        c.feed(b"\x1b", t0);
        c.push(Event::Resize(geometry::Size::new(80, 24)));
        assert_eq!(c.grace_end(), Some(ms(t0, 25)));
        assert!(matches!(c.pop_front(), Some(Event::Resize(_))));
    }
}
