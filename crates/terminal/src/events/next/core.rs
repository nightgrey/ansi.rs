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

pub const DEFAULT_GRACE: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub struct Core {
    decoder: Decoder,
    pub(crate) queue: VecDeque<Event>,
    scratch: Vec<Event>,
    /// When the decoder last received bytes and is still holding an
    /// ambiguous prefix (lone ESC, partial CSI, ...).
    pending: Option<Instant>,
    eof: bool
}

impl Core {
    const GRACE: Duration = Duration::from_millis(25);
    const MAX: usize = 512;

    pub fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            queue: VecDeque::new(),
            scratch: vec![],
            pending: None,
            eof: false
        }
    }

    pub fn feed(&mut self, bytes: &[u8], now: Instant) {
        self.decoder.feed_with(bytes, |event| Self::push_into(&mut self.queue, event));
        self.pending = self.decoder.has_pending().then_some(now);
    }

    pub fn push_into(queue: &mut VecDeque<Event>, event: Event) {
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
    pub fn push(&mut self, event: Event) {
        Self::push_into(&mut self.queue, event)
    }
    
    pub fn pop(&mut self) -> Option<Event> {
        self.queue.pop_front()
    }

    pub fn pop_first(&mut self, f: &mut impl FnMut(&Event) -> bool) -> Option<Event> {
        self.queue.remove(self.queue.iter().position(f)?)
    }

    pub fn contains(&self, f: &mut impl FnMut(&Event) -> bool) -> bool {
        self.queue.iter().any(|e| f(e))
    }
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    pub fn grace(&self) -> Option<Instant> {
        self.pending.map(|t| t + Self::GRACE)
    }

    pub fn flush(&mut self) {
        self.decoder.flush_with(|event| Self::push_into(&mut self.queue, event));
        self.pending = None;
    }

    pub fn flush_grace(&mut self) -> bool {
        self.flush_grace_at(Instant::now())
    }

    pub fn flush_grace_at(&mut self, instant: Instant) -> bool {
        if self.grace().is_some_and(|grace| instant >= grace) {
            self.flush();
            true
        } else {
            false
        }
    }
    pub fn finish(&mut self) { self.flush(); self.eof = true; }
    pub fn len(&self) -> usize {
        self.queue.len()
    }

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
        c.feed(b"\x1b", t0);
        assert!(c.pop().is_none());
        assert!(c.flush_grace_at(t0 + Duration::from_millis(25)));
        assert_eq!(c.pop(), Some(Key::Escape.into()));
        assert!(c.pop().is_none());
        assert_eq!(c.grace(), None);
    }
    #[test]
    #[serial]
    fn complete_input_has_no_deadline() {
        let mut c = Core::new();
        c.feed(b"a", Instant::now());
        assert!(c.pop().is_some());
        assert_eq!(c.grace(), None);
    }

    #[test]
    #[serial]
    fn lone_esc_waits_then_flushes() {
        let (mut c, t0) = (Core::new(), Instant::now());
        c.feed(b"\x1b", t0);
        assert!(c.pop().is_none());
        assert_eq!(c.grace(), Some(t0 + Duration::from_millis(25)));

        assert!(!c.flush_grace_at(t0 + Duration::from_millis(24)));
        assert!(c.pop().is_none());

        assert!(c.flush_grace_at(ms(t0, 25)));
        assert!(c.pop().is_some());
        assert_eq!(c.grace(), None);
    }

    #[test]
    #[serial]
    fn completing_the_sequence_cancels_the_deadline() {
        let (mut c, t0) = (Core::new(), Instant::now());
        c.feed(b"\x1b", t0);
        c.feed(b"[A", ms(t0, 10));
        assert!(c.pop().is_some());
        assert!(c.pop().is_none());
        assert_eq!(c.grace(), None);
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
        assert!(c.pop().is_some()); // the completed sequence
        assert!(c.pop().is_none());
        assert_eq!(c.grace(), Some(ms(t0, 40)));
        assert!(!c.flush_grace_at(ms(t0, 25)));
    }

    #[test]
    #[serial]
    fn slow_partial_sequence_keeps_extending() {
        // `ESC [` then, 20ms later, `A`: still one sequence, never split.
        let (mut c, t0) = (Core::new(), Instant::now());
        c.feed(b"\x1b[", t0);
        assert!(!c.flush_grace_at(ms(t0, 20)));
        c.feed(b"A", ms(t0, 20));
        assert!(c.pop().is_some());
        assert!(c.pop().is_none());
    }

    #[test]
    #[serial]
    fn pushed_events_do_not_touch_the_timer() {
        let (mut c, t0) = (Core::new(), Instant::now());
        c.feed(b"\x1b", t0);
        c.push(Event::Resize(geometry::Size::new(80, 24)));
        assert_eq!(c.grace(), Some(ms(t0, 25)));
        assert!(matches!(c.pop(), Some(Event::Resize(_))));
    }
}
