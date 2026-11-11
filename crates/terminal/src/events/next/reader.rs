use super::*;
use ansi::{Drain, Event};
use std::io;
use std::io::ErrorKind;
use std::time::{Duration, Instant};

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
    /// Returns a platform-specific waker that can unblock [`poll`](Self::poll) and
    /// [`read`](Self::read) calls.
    pub fn waker(&self) -> Waker {
        self.src.waker()
    }

    pub fn poll(
        &mut self,
        duration: Option<Duration>,
        mut f: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        self.poll_until(duration.map(|d| Instant::now() + d), f)
    }

    /// `until`: absolute deadline, `None` = forever.
    /// `want`:  events failing it stay queued, in order, for the caller's caller.
    /// Returns `Ok(None)` on deadline or wake.
    pub fn poll_until(
        &mut self,
        until: Option<Instant>,
        mut f: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        loop {
            // 1. Queued events first, including those left by an outer caller.
            if let Some(e) = self.core.pop_first(&mut f) {
                return Ok(Some(e));
            }

            // 2. Only after the queue is drained does EOF become an error.
            if self.eof {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }

            // 3. Silence has outlasted the grace period: decode the prefix as-is.
            if self.core.flush_grace() {
                continue;
            }

            // 4. Sleep until input, a signal, a wake, the ESC deadline or `until`.
            let ready = self.src.wait(match (until, self.core.grace()) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (x, None) | (None, x) => x,
            })?;

            if ready.sigwinch() && self.src.drain_sigwinch()? {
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
                return Ok(self.core.pop_first(&mut f));
            }
        }
    }

    pub fn read(&mut self, duration: Option<Duration>) -> io::Result<Option<Event>> {
        self.poll(duration, |_| true)
    }

    pub fn try_read(&mut self) -> io::Result<Option<Event>> {
        self.poll(Some(Duration::ZERO), |_| true)
    }

    pub fn drain(&mut self) -> io::Result<impl Iterator<Item = Event> + '_> {
        if self.src.drain_sigwinch()? {
            self.core.push(Event::Resize(self.src.size()?));
        }
        if !self.core.is_eof() {
            const MAX_FILLS: usize = 64; // bound under a flood: 64 x 16 KiB per drain
            for _ in 0..MAX_FILLS {
                match self.src.fill(&mut self.buf) {
                    Ok(Some(n)) => self.core.feed(&self.buf[..n], Instant::now()),
                    Ok(None) => break,
                    Err(error) => match error.kind() {
                        ErrorKind::UnexpectedEof => {
                            self.core.finish();
                            break;
                        },
                        _ => return Err(error)
                    }
                }
            }
            self.core.flush_grace(); // grace may have expired while you were rendering
        }
        let n = self.core.len();
        // EOF is an error only once there's nothing left to deliver.
        if n == 0 && self.core.is_eof() {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(std::iter::from_fn(move || self.core.pop()).take(n))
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
        assert_eq!(reader.read(Duration::from_millis(60).into())?, None);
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
            reader.read(Duration::from_secs(1).into())?,
            Some(Event::from(ansi::KeyEvent::Down('a')))
        );
        Ok(())
    }
}
