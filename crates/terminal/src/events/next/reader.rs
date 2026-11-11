use super::*;
use ansi::Event;
use std::io;
use std::io::ErrorKind;
use std::time::{Duration, Instant};
use crate::EventReader;

pub struct Reader {
    src: Source,
    core: Core,
    buf: Box<[u8]>,
    eof: bool,
}

impl Reader {
    pub fn try_new() -> io::Result<Self> {
        Ok(Self {
            src: Source::try_new()?,
            core: Core::new(),
            buf: vec![0; 4 * 1024].into_boxed_slice(),
            eof: false,
        })
    }
    pub fn waker(&self) -> Waker {
        self.src.waker()
    }

    /// `until`: absolute deadline, `None` = forever.
    /// `want`:  events failing it stay queued, in order, for the caller's caller.
    /// Returns `Ok(None)` on deadline or wake.
    pub fn poll(
        &mut self,
        until: Option<Instant>,
        mut f: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        loop {
            // 1. Queued events first, including those left by an outer caller.
            if let Some(e) = self.core.take_first(&mut f) {
                return Ok(Some(e));
            }
            // 2. Only after the queue is drained does EOF become an error.
            if self.eof {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            // 3. Silence has outlasted the grace period: decode the prefix as-is.
            if self.core.flush_pending_at(Instant::now()) {
                continue;
            }

            // 4. Sleep until input, a signal, a wake, the ESC deadline or `until`.
            let ready = self.src.wait(match (until, self.core.grace_end()) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (x, None) | (None, x) => x,
            })?;

            if ready.sigwinch() && self.src.drain_sig()? {
                let size = self.src.size()?;
                self.core.push(Event::Resize(size));
            }
            if ready.tty() {
                match self.src.fill(&mut self.buf) {
                    Ok(Some(n)) => self.core.feed(&self.buf[..n], Instant::now()),
                    Ok(None) => {}
                    Err(error) => match error.kind() {
                        ErrorKind::UnexpectedEof => {
                            self.core.flush();
                            self.eof = true;
                        }
                        _ => return Err(error)
                    },
                }
            }
            if ready.wake() {
                self.src.drain_wake()?;
                return Ok(None);
            }
            // 5. Deadline last, so a zero budget still gets one non-blocking
            //    fill, and anything it produced is returned on the next lap.
            if until.is_some_and(|u| Instant::now() >= u) {
                return Ok(self.core.take_first(&mut f));
            }
        }
    }

    pub fn read(&mut self, duration: impl Into<Option<Duration>>) -> io::Result<Option<Event>> {
        self.poll(duration.into().map(|d| Instant::now() + d), |_| true)
    }
    pub fn try_read(&mut self) -> io::Result<Option<Event>> {
        self.poll(Some(Instant::now()), |_| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::{pty, PtyRaw};
    use serial_test::serial;
    use std::io::Write;
    use std::time::{Duration, Instant};

    // Every test here shares the process-wide PTY, and a reader that loses the
    // race for a byte blocks on the descriptor: run them one at a time.
    #[test]
    #[serial]
    fn timed_poll_returns_when_idle() -> io::Result<()> {
        let mut reader = Reader::try_new()?;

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
        let mut reader = Reader::try_new()?;

        let t = Instant::now();
        assert_eq!(reader.try_read()?, None);
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        Ok(())
    }

    #[test]
    #[serial]
    fn reads_the_event_that_arrives() -> io::Result<()> {
        let mut reader = Reader::try_new()?;

        pty().write_all(b"a")?;
        assert_eq!(
            reader.read(Duration::from_secs(1))?,
            Some(Event::from(ansi::KeyEvent::Down('a')))
        );
        Ok(())
    }
}
