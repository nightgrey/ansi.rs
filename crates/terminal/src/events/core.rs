use std::collections::VecDeque;
use std::iter;
use std::ops::RangeBounds;
use std::time::{Duration, Instant};

use ansi::{Decoder, Event};

pub const DEFAULT_GRACE: Duration = Duration::from_millis(100);
#[derive(Debug)]
pub struct EventCore {
    decoder: Decoder,
    queue: VecDeque<Event>,
    pending: Option<Instant>,
    eof: bool,
}

impl EventCore {
    const GRACE: Duration = Duration::from_millis(25);
    const MAX: usize = 512;

    pub fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            queue: VecDeque::new(),
            pending: None,
            eof: false,
        }
    }

    pub fn run(&mut self, bytes: &[u8], f: impl FnMut(Event)) {
        self.decoder.run(bytes, f);
        self.pending = self.decoder.has_pending().then_some(Instant::now());
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.decoder
            .run(bytes, |event| Self::push_impl(&mut self.queue, event));
        self.pending = self.decoder.has_pending().then_some(Instant::now());
    }

    pub fn push(&mut self, event: Event) {
        Self::push_impl(&mut self.queue, event)
    }

    pub fn pop(&mut self) -> Option<Event> {
        self.queue.pop_front()
    }

    pub fn pop_first(&mut self, predicate: &mut impl FnMut(&Event) -> bool) -> Option<Event> {
        self.queue.remove(self.first(predicate)?)
    }

    pub fn first(&self, predicate: &mut impl FnMut(&Event) -> bool) -> Option<usize> {
        self.queue.iter().position(predicate)
    }

    pub fn contains(&self, predicate: &mut impl FnMut(&Event) -> bool) -> bool {
        self.queue.iter().rev().any(predicate)
    }

    pub fn is_eof(&self) -> bool {
        self.eof
    }

    pub fn grace(&self) -> Option<Instant> {
        self.pending.map(|t| t + Self::GRACE)
    }

    pub fn drain(&mut self, range: impl RangeBounds<usize>) -> DrainCore {
        self.queue.drain(range)
    }

    pub fn flush(&mut self) {
        self.decoder
            .flush_with(|event| Self::push_impl(&mut self.queue, event));
        self.pending = None;
    }

    pub fn flush_with(&mut self, f: impl FnMut(Event)) {
        self.decoder.flush_with(f);
        self.pending = None;
    }

    pub fn flush_grace(&mut self) -> bool {
        if self.grace().is_some_and(|grace| Instant::now() >= grace) {
            self.flush();
            true
        } else {
            false
        }
    }

    pub fn flush_grace_with(&mut self, f: impl FnMut(Event)) -> bool {
        if self.grace().is_some_and(|grace| Instant::now() >= grace) {
            self.flush_with(f);
            true
        } else {
            false
        }
    }

    pub fn finish(&mut self) {
        self.flush();
        self.eof = true;
    }

    pub fn finish_with(&mut self, f: impl FnMut(Event)) {
        self.flush_with(f);
        self.eof = true;
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    fn push_impl(queue: &mut VecDeque<Event>, event: Event) {
        match &event {
            // Resize is idempotent state: only the latest matters.
            Event::Resize(_) => {
                if let Some(slot) = queue
                    .iter_mut()
                    .rev()
                    .find(|x| matches!(x, Event::Resize(_)))
                {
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
}

impl Default for EventCore {
    fn default() -> Self {
        EventCore::new()
    }
}

pub type DrainCore<'a> = std::collections::vec_deque::Drain<'a, Event>;

#[cfg(test)]
mod tests {
    //! No ptys, no sleeping: time is just a number we pass in.

    use super::*;
    use ansi::{Event, Key, KeyEvent};
    use serial_test::serial;
    use std::thread::sleep;

    fn ms(base: Instant, n: u64) -> Instant {
        base + Duration::from_millis(n)
    }

    #[test]
    #[serial]
    fn complete_input_has_no_deadline() {
        let mut c = EventCore::new();
        c.feed(b"a");
        assert!(c.pop().is_some());
        assert_eq!(c.grace(), None);
    }

    #[test]
    #[serial]
    fn lone_esc_waits_then_flushes() {
        let (mut c, now) = (EventCore::new(), Instant::now());
        c.feed(b"\x1b");
        assert!(c.pop().is_none());
        assert_eq!(c.grace(), Some(now + Duration::from_millis(25)));

        sleep(Duration::from_millis(24));
        assert!(!c.flush_grace());
        assert!(c.pop().is_none());
        sleep(Duration::from_millis(25));

        assert!(c.flush_grace());
        assert!(c.pop().is_some());
        assert_eq!(c.grace(), None);
    }

    #[test]
    #[serial]
    fn completing_the_sequence_cancels_the_deadline() {
        let (mut c, t0) = (EventCore::new(), Instant::now());
        c.feed(b"\x1b");
        sleep(Duration::from_millis(25));
        c.feed(b"[A");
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
        let (mut c, t0) = (EventCore::new(), Instant::now());
        c.feed(b"\x1b");
        sleep(Duration::from_millis(15));

        c.feed(b"[A\x1b");
        assert!(c.pop().is_some()); // the completed sequence
        assert!(c.pop().is_none());
        assert_eq!(c.grace(), Some(ms(t0, 40)));
        sleep(Duration::from_millis(10));

        assert!(!c.flush_grace());
    }

    #[test]
    #[serial]
    fn slow_partial_sequence_keeps_extending() {
        // `ESC [` then, 20ms later, `A`: still one sequence, never split.
        let (mut c, t0) = (EventCore::new(), Instant::now());
        c.feed(b"\x1b[");
        sleep(Duration::from_millis(20));
        assert!(!c.flush_grace());
        c.feed(b"A");
        assert!(c.pop().is_some());
        assert!(c.pop().is_none());
    }

    #[test]
    #[serial]
    fn pushed_events_do_not_touch_the_timer() {
        let (mut core, now) = (EventCore::new(), Instant::now());
        core.feed(b"\x1b");
        core.push(Event::Resize(geometry::Size::new(80, 24)));
        assert_eq!(core.grace(), Some(now + Duration::from_millis(25)));
        assert!(matches!(core.pop(), Some(Event::Resize(_))));
    }
}
