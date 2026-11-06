use super::*;
use crate::EventSource;
use ansi::Event;
use parking_lot::{Mutex, MutexGuard};
use std::io;
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A reader of events from the terminal's input handle.
///
/// Cloning is cheap: every clone shares one source behind one lock, so at most
/// one thread is ever waiting on the terminal.
///
/// # Re-entrancy
///
/// A reading method holds the lock until it returns, and the lock is not
/// reentrant. Reading from a thread that is already inside a read — say, from a
/// predicate passed to [`find`](Self::find) — deadlocks. Do the reading in one
/// place and hand the events on.
#[derive(Debug, Clone)]
pub struct EventReader {
    source: Arc<Mutex<EventSource>>,
    waker: Waker,
}

impl EventReader {
    pub fn try_new() -> io::Result<Self> {
        let source = EventSource::try_new()?;
        Ok(Self {
            waker: source.waker(),
            source: Arc::new(Mutex::new(source)),
        })
    }

    pub fn try_with(fd: OwnedFd) -> io::Result<Self> {
        let source = EventSource::try_with(fd)?;
        Ok(Self {
            waker: source.waker(),
            source: Arc::new(Mutex::new(source)),
        })
    }

    /// Returns a platform-specific waker that can unblock [`poll`](Self::poll) and
    /// [`read`](Self::read) calls.
    ///
    /// The waker is cheap to clone and can be freely moved to another thread. Calling its
    /// `wake` method does not require the calling thread to hold the [`EventReader`]'s internal
    /// lock, so it can be called while a [`read`](Self::read) or [`poll`](Self::poll) call is
    /// blocked on another thread or clone of this reader. A woken [`read`](Self::read) call
    /// returns `Ok(None)`.
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    pub fn lock(&self) -> MutexGuard<EventSource> {
        self.source.lock()
    }

    pub fn poll(
        &self,
        duration: impl Into<Option<Duration>>,
        pred: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        let deadline = duration.into().map(|duration| Instant::now() + duration);

        let mut source = match deadline {
            // The one budget covers both waiting for the lock and waiting for
            // input: a blocked reader must not hand the caller a timeout it
            // has already spent.
            Some(deadline) => match self.source.try_lock_until(deadline) {
                Some(source) => source,
                // Another thread owns the source and will consume whatever
                // arrives, so there is nothing left to wait for.
                None => return Ok(None),
            },
            None => self.source.lock(),
        };

        source.poll_until(deadline, pred)
    }

    /// Blocks up to `duration` for the next event; `None` waits forever.
    pub fn read(&self, duration: impl Into<Option<Duration>>) -> io::Result<Option<Event>> {
        self.poll(duration, |_| true)
    }

    /// Returns an event only if one is already available.
    pub fn try_read(&self) -> io::Result<Option<Event>> {
        self.poll(Duration::ZERO, |_| true)
    }

    /// Blocks up to `duration` for the first event that satisfies `pred`.
    pub fn find(
        &self,
        duration: impl Into<Option<Duration>>,
        pred: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        self.poll(duration, pred)
    }

    /// Returns the first queued event that satisfies `pred`, without waiting.
    pub fn try_find(&self, pred: impl FnMut(&Event) -> bool) -> io::Result<Option<Event>> {
        self.poll(Duration::ZERO, pred)
    }

    /// Drains the events that are available right now.
    ///
    /// Stops at the first I/O error: an iterator cannot report one, and
    /// continuing would spin on a dead source.
    pub fn drain(&self) -> impl Iterator<Item = Event> {
        let mut source = self.source.lock();
        let mut failed = false;
        std::iter::from_fn(move || {
            if failed {
                return None;
            }

            match source.poll_until(Some(Instant::now()), |_| true) {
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
    use crate::pty::PtyRaw;
    use serial_test::serial;
    use std::io::Write;
    use std::time::{Duration, Instant};

    // Every test here shares the process-wide PTY, and a reader that loses the
    // race for a byte blocks on the descriptor: run them one at a time.
    #[test]
    #[serial]
    fn timed_poll_returns_when_idle() -> io::Result<()> {
        let pty = PtyRaw::new();
        let reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

        let t = Instant::now();
        assert_eq!(reader.read(Duration::from_millis(60))?, None);
        assert!(
            t.elapsed() >= Duration::from_millis(50),
            "{:?}",
            t.elapsed()
        );
        assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
        Ok(())
    }

    #[test]
    #[serial]
    fn try_read_returns_immediately_when_idle() -> io::Result<()> {
        let pty = PtyRaw::new();
        let reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

        let t = Instant::now();
        assert_eq!(reader.try_read()?, None);
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        Ok(())
    }

    #[test]
    #[serial]
    fn reads_the_event_that_arrives() -> io::Result<()> {
        let mut pty = PtyRaw::new();
        let reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

        pty.write_all(b"a")?;
        assert_eq!(
            reader.read(Duration::from_secs(1))?,
            Some(Event::from(ansi::KeyEvent::Down('a')))
        );
        Ok(())
    }
}
