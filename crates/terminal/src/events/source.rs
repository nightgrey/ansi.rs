use super::*;
use ansi::Event;
use std::io;
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};
use utils::Timeout;

/// A reader of decoded [events](Event) from one terminal input source.
///
/// Every reading method is the same loop: hand out what is already decoded,
/// then wait for more input, anchored to one absolute deadline.
#[derive(Debug)]
pub struct EventSource {
    source: RawEventSource,
    core: Core,
    skipped: Vec<Event>,
}

impl EventSource {
    pub fn try_new() -> io::Result<Self> {
        let source = RawEventSource::try_new()?;
        Ok(Self {
            source,
            skipped: Vec::new(),
            core: Core::default(),
        })
    }

    pub fn try_with(fd: OwnedFd) -> io::Result<Self> {
        let source = RawEventSource::try_with(fd)?;
        Ok(Self {
            source,
            skipped: Vec::new(),
            core: Core::default(),
        })
    }

    pub fn with_grace(mut self, duration: Duration) -> Self {
        self.core.set_grace(duration);
        self
    }

    /// Handle for waking a blocked [`poll`](Self::poll) from another thread.
    pub fn waker(&self) -> Waker {
        self.source.waker()
    }

    pub fn poll(
        &mut self,
        duration: impl Into<Option<Duration>>,
        pred: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        let deadline = duration.into().map(|duration| Instant::now() + duration);
        self.poll_until(deadline, pred)
    }

    /// [`poll`](Self::poll) with an absolute deadline; `None` waits forever.
    ///
    /// A call ends in exactly one of three ways: an event that satisfies
    /// `pred`, the deadline, or an error. Note what is *not* in that list — a
    /// wake-up with nothing to give is never retried at the same instant, so
    /// the loop cannot degrade into a busy poll.
    pub fn poll_until(
        &mut self,
        deadline: Option<Instant>,
        mut pred: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        let result = 'poll: loop {
            // What is already decoded costs no syscall.
            while let Some(event) = self.core.pop_front() {
                if pred(&event) {
                    break 'poll Ok(Some(event));
                }
                self.skipped.push(event);
            }

            // Wait for input, but never past the caller's deadline or the
            // decoder's grace deadline (`None` is "no deadline", not "now").
            let now = Instant::now();
            let deadline = match (deadline, self.core.grace_end()) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (some, None) | (None, some) => some,
            };

            let step = match self.source.poll_until(deadline) {
                Ok(step) => step,
                // The skipped events must go back even when the source fails,
                // otherwise they would be replayed out of order later.
                Err(error) => break 'poll Err(error),
            };

            match step {
                Some(RawEvent::Bytes(bytes)) => self.core.feed(bytes, now),
                Some(RawEvent::Resize(size)) => self.core.push_back(Event::Resize(size)),
                Some(RawEvent::Notify) => break 'poll Ok(None),
                None => {
                    let now = Instant::now();
                    // A partial sequence that has been silent for the whole
                    // grace period is decoded as-is.
                    if self.core.flush_pending_at(now) {
                        continue;
                    }
                    // Nothing arrived and nothing is due: stop. Polling again
                    // here, at the same instant, would never terminate.
                    if deadline.is_some_and(|deadline| now >= deadline) {
                        break 'poll Ok(None);
                    }
                }
            }
        };

        self.core.extend_front(self.skipped.drain(..));
        result
    }

    /// Blocks up to `duration` for the next event; `None` waits forever.
    pub fn read(&mut self, duration: impl Into<Option<Duration>>) -> io::Result<Option<Event>> {
        self.poll(duration, |_| true)
    }

    /// Returns an event only if one is already available.
    pub fn try_read(&mut self) -> io::Result<Option<Event>> {
        self.poll(Duration::ZERO, |_| true)
    }

    /// Blocks up to `duration` for the first event that satisfies `pred`.
    pub fn find(
        &mut self,
        duration: impl Into<Option<Duration>>,
        pred: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        self.poll(duration, pred)
    }

    /// Returns the first queued event that satisfies `pred`, without waiting.
    pub fn try_find(&mut self, pred: impl FnMut(&Event) -> bool) -> io::Result<Option<Event>> {
        self.poll(Duration::ZERO, pred)
    }

    /// Drains the events that are available right now.
    ///
    /// Stops at the first I/O error: an iterator cannot report one, and
    /// continuing would spin on a dead source.
    pub fn drain(&mut self) -> impl Iterator<Item = Event> {
        let mut failed = false;
        std::iter::from_fn(move || {
            if failed {
                return None;
            }

            match self.poll_until(Some(Instant::now()), |_| true) {
                Ok(event) => event,
                Err(_) => {
                    failed = true;
                    None
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::*;
    use ansi::{Key, KeyEvent};
    use serial_test::serial;
    use std::io::Write;
    use std::thread::sleep;

    const LONG: Duration = Duration::from_secs(1);
    const SHORT: Duration = Duration::from_millis(5);

    #[test]
    #[serial]
    fn lone_esc_flushes_after_timeout() -> io::Result<()> {
        let mut pty = PtyRaw::new();
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;

        pty.write_all(b"\x1b")?;
        let t = Instant::now();
        assert_eq!(
            source.read(LONG)?,
            Some(Event::from(KeyEvent::Down(Key::Escape)))
        );
        let elapsed = t.elapsed();
        assert!(
            elapsed >= Duration::from_millis(20),
            "flushed too early: {elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_millis(500),
            "flushed too late: {elapsed:?}"
        );
        Ok(())
    }

    #[test]
    #[serial]
    fn sequence_split_across_reads_is_one_event() -> io::Result<()> {
        let mut pty = PtyRaw::new();
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;

        pty.write_all(b"\x1b")?;
        sleep(Duration::from_millis(10));
        pty.write_all(b"[A")?;

        assert_eq!(source.read(LONG)?, Some(Event::Keydown(Key::Up)));
        assert_eq!(source.try_read()?, None);
        Ok(())
    }

    #[test]
    #[serial]
    fn waker_returns_none() -> io::Result<()> {
        let pty = PtyRaw::new();
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;
        let waker = source.waker();

        let t = std::thread::spawn(move || {
            sleep(Duration::from_millis(50));
            waker.wake().unwrap();
        });
        assert_eq!(source.read(SHORT)?, None);
        t.join().unwrap();
        Ok(())
    }

    #[test]
    #[serial]
    fn wait_for_preserves_skipped_events() -> io::Result<()> {
        let mut pty = PtyRaw::new();
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;

        pty.write_all(b"abc")?;
        assert_eq!(
            source.find(LONG, |e| e.eq(&Event::Key(KeyEvent::Down(Key::Char('c')))))?,
            Some(Event::Key(KeyEvent::Down(Key::Char('c'))))
        );
        assert_eq!(source.try_read()?, Some(Event::from(KeyEvent::Down('a'))));
        assert_eq!(source.try_read()?, Some(Event::from(KeyEvent::Down('b'))));
        assert_eq!(source.try_read()?, None);
        Ok(())
    }

    #[test]
    #[serial]
    fn resize_mid_esc_does_not_disturb_timer() -> io::Result<()> {
        let mut pty = PtyRaw::new();
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;

        pty.write_all(b"\x1b")?;
        signal_hook::low_level::raise(signal_hook::consts::SIGWINCH)?;

        assert!(matches!(source.read(LONG)?, Some(Event::Resize(_))));
        Ok(())
    }

    /// An idle source must give the thread back when the deadline expires.
    #[test]
    #[serial]
    fn idle_source_returns_at_the_deadline() -> io::Result<()> {
        let pty = PtyRaw::new();
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;

        let t = Instant::now();
        assert_eq!(source.find(Duration::from_millis(60), |_| false)?, None);
        let elapsed = t.elapsed();
        assert!(
            elapsed >= Duration::from_millis(50),
            "returned before the deadline: {elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(1),
            "returned too late: {elapsed:?}"
        );
        Ok(())
    }

    /// `try_read` is a non-blocking call, not a zero-length wait for input.
    #[test]
    #[serial]
    fn try_read_does_not_block() -> io::Result<()> {
        let pty = PtyRaw::new();
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;

        let t = Instant::now();
        assert_eq!(source.try_read()?, None);
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        Ok(())
    }

    /// A blocking poll must still wake for the decoder's grace deadline.
    #[test]
    #[serial]
    fn blocking_poll_honours_the_grace_deadline() -> io::Result<()> {
        let mut pty = PtyRaw::new();
        let mut source =
            EventSource::try_with(pty.try_clone_to_owned()?)?.with_grace(Duration::from_millis(20));

        pty.write_all(b"\x1b")?;
        let t = Instant::now();
        assert_eq!(
            source.poll(None, |_| true)?,
            Some(Event::from(KeyEvent::Down(Key::Escape)))
        );
        assert!(
            t.elapsed() < Duration::from_millis(500),
            "{:?}",
            t.elapsed()
        );
        Ok(())
    }

    /// After the grace deadline fires, the rest of the caller's budget is
    /// still honoured rather than being spent on the decoded event.
    #[test]
    #[serial]
    fn grace_flush_does_not_end_the_callers_timeout() -> io::Result<()> {
        let mut pty = PtyRaw::new();
        let mut source =
            EventSource::try_with(pty.try_clone_to_owned()?)?.with_grace(Duration::from_millis(20));

        pty.write_all(b"\x1b")?;
        let t = Instant::now();
        // Reject the ESC that the grace deadline decodes: the call must keep
        // waiting until its own 150ms deadline.
        assert_eq!(source.find(Duration::from_millis(150), |_| false)?, None);
        let elapsed = t.elapsed();
        assert!(
            elapsed >= Duration::from_millis(140),
            "gave up with the grace deadline: {elapsed:?}"
        );
        // The rejected event is still there.
        assert_eq!(
            source.try_read()?,
            Some(Event::from(KeyEvent::Down(Key::Escape)))
        );
        Ok(())
    }

    /// A dead source must report an error: callers loop on these results, and
    /// `None` would make them spin at 100% CPU.
    #[test]
    #[serial]
    fn dead_source_errors_instead_of_returning_none() -> io::Result<()> {
        let mut pty = PtyRaw::try_open()?;
        let mut source = EventSource::try_with(pty.try_clone_to_owned()?)?;

        drop(pty);
        assert!(source.find(LONG, |_| false).is_err());
        Ok(())
    }
}
