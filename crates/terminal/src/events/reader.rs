use super::*;
use ansi::{Event};
use std::io;
use std::io::ErrorKind;
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};
use utils::{Timeout};

#[derive(Debug)]
pub struct EventReader {
    source: EventSource,
    core: EventCore,
    buf: Box<[u8]>,
    last_contains: Option<usize>
}

impl EventReader {
    pub fn try_new() -> io::Result<Self> {
        Ok(Self {
            source: EventSource::try_new()?,
            core: EventCore::new(),
            buf: vec![0; 4 * 1024].into_boxed_slice(),
            last_contains: None
        })
    }

    pub fn try_with(fd: OwnedFd) -> io::Result<Self> {
        Ok(Self {
            source: EventSource::try_with(fd)?,
            core: EventCore::new(),
            buf: vec![0; 4 * 1024].into_boxed_slice(),
            last_contains: None
        })
    }
    /// Returns a platform-specific waker that can unblock [`poll`](Self::poll) and
    /// [`read`](Self::read) calls.
    pub fn waker(&self) -> Waker {
        self.source.waker()
    }

    pub fn wait(
        &mut self,
        timeout: impl Into<Option<Duration>>,
        mut predicate: impl FnMut(&Event) -> bool,
    ) -> io::Result<bool> {
        let timeout = Timeout::new(timeout);
        loop {
            // 1. Queued events first, including those left by an outer caller.
            if self.core.contains(&mut predicate) {
                return Ok(true);
            }

            // 2. Only after the queue is drained does EOF become an error.
            if self.core.is_eof() {
                return Err(ErrorKind::UnexpectedEof.into());
            }

            // 3. Silence has outlasted the grace period: decode the prefix as-is.
            if self.core.flush_grace() {
                continue;
            }

            // 4. Sleep until input, a signal, a wake, the ESC deadline or `until`.
            let ready = self.source.wait(match (timeout.end(), self.core.grace()) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (x, None) | (None, x) => x,
            })?;

            if ready.sigwinch() && self.source.drain_sigwinch()? {
                self.core.push(Event::Resize(self.source.size()?));
            }

            if ready.tty() {
                let fill = self.source.drain_tty(&mut self.buf);
                match fill {
                    Ok(Some(n)) => self.core.feed(&self.buf[..n]),
                    Ok(None) => {}
                    Err(error) => match error.kind() {
                        ErrorKind::UnexpectedEof => self.core.finish(),
                        _ => return Err(error)
                    },
                }
            }
            if ready.wake() {
                self.source.drain_wake()?;
                return Ok(false);
            }

            // 5. Deadline last, so a zero budget still gets one non-blocking
            //    fill, and anything it produced is returned on the next lap.
            if timeout.has_elapsed() {
                return Ok(self.core.contains(&mut predicate));
            }
        }
    }

    pub fn poll(
        &mut self,
        timeout: impl Into<Option<Duration>>,
        mut predicate: impl FnMut(&Event) -> bool,
    ) -> io::Result<Option<Event>> {
        let timeout = Timeout::new(timeout);
        loop {
            // 1. Queued events first, including those left by an outer caller.
            if let Some(event) = self.core.pop_first(&mut predicate) {
                return Ok(Some(event));
            }

            // 2. Only after the queue is drained does EOF become an error.
            if self.core.is_eof() {
                return Err(ErrorKind::UnexpectedEof.into());
            }

            // 3. Silence has outlasted the grace period: decode the prefix as-is.
            if self.core.flush_grace() {
                continue;
            }

            // 4. Sleep until input, a signal, a wake, the ESC deadline or `until`.
            let ready = self.source.wait(match (timeout.end(), self.core.grace()) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (x, None) | (None, x) => x,
            })?;

            if ready.sigwinch() && self.source.drain_sigwinch()? {
                self.core.push(Event::Resize(self.source.size()?));
            }

            if ready.tty() {
                let fill = self.source.drain_tty(&mut self.buf);
                match fill {
                    Ok(Some(n)) => self.core.feed(&self.buf[..n]),
                    Ok(None) => {}
                    Err(error) => match error.kind() {
                        ErrorKind::UnexpectedEof => self.core.finish(),
                        _ => return Err(error)
                    },
                }
            }

            if ready.wake() {
                self.source.drain_wake()?;
                return Ok(None);
            }

            // 5. Deadline last, so a zero budget still gets one non-blocking
            //    fill, and anything it produced is returned on the next lap.
            if timeout.has_elapsed() {
                return Ok(self.core.pop_first(&mut predicate));
            }
        }
    }
    
    pub fn read(&mut self, duration: impl Into<Option<Duration>>) -> io::Result<Option<Event>> {
        self.poll((duration), |_| true)
    }

    pub fn try_read(&mut self) -> io::Result<Option<Event>> {
        self.poll(Duration::ZERO, |_| true)
    }

    pub fn pop(&mut self) -> Option<Event> {
        self.core.pop()
    }

    pub fn pop_first(&mut self, f: &mut impl FnMut(&Event) -> bool) -> Option<Event> {
        self.core.pop_first(f)
    }

    pub fn drain(&mut self) -> io::Result<core::DrainCore<'_>> {
        let amount = self.pump()?;
        // EOF is an error only once there's nothing left to deliver.
        if amount == 0 && self.core.is_eof() {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        Ok(self.core.drain(..amount))
    }
    
    pub fn drain_with(&mut self, mut f: impl FnMut(Event)) -> io::Result<()> {
        if self.source.drain_sigwinch()? {
            f(Event::Resize(self.source.size()?));
        }
        if !self.core.is_eof() {
            const MAX_FILLS: usize = 64;
            for _ in 0..MAX_FILLS {
                match self.source.drain_tty(&mut self.buf) {
                    Ok(Some(n)) => self.core.run(&self.buf[..n], |e| f(e)),
                    Ok(None) => break,
                    Err(error) => match error.kind() {
                        ErrorKind::UnexpectedEof => {
                            self.core.finish_with(|e| f(e));
                            break;
                        },
                        _ => return Err(error)
                    }
                }
            }
            self.core.flush_grace_with(f);
        }
        Ok(())
    }

    pub fn pump(&mut self) -> io::Result<usize> {
        if self.source.drain_sigwinch()? {
            self.core.push(Event::Resize(self.source.size()?));
        }
        if !self.core.is_eof() {
            const MAX_FILLS: usize = 64;
            for _ in 0..MAX_FILLS {
                match self.source.drain_tty(&mut self.buf) {
                    Ok(Some(n)) => self.core.feed(&self.buf[..n]),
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
            self.core.flush_grace();
        }

        Ok(self.core.len())
    }

    /// Returns the amount of pending events
    pub fn len(&self) -> usize {
        self.core.len()
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::{pty, PtyRaw};
    use serial_test::serial;
    use std::io::Write;
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};
    use smol::stream::StreamExt;

    #[test]
    #[serial]
    fn timed_poll_returns_when_idle() -> io::Result<()> {
        let mut reader = EventReader::try_new()?;

        let t = Instant::now();
        dbg!(reader.read(Duration::from_millis(60))?);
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
        let mut reader = EventReader::try_new()?;

        let t = Instant::now();
        assert_eq!(reader.try_read()?, None);
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        Ok(())
    }

    #[test]
    #[serial]
    fn reads_the_evesnt_that_arrives() -> io::Result<()> {
        let mut reader = EventReader::try_new()?;

        pty().write_all(b"a")?;
        assert_eq!(
            reader.read(Duration::from_secs(1))?,
            Some(Event::from(ansi::KeyEvent::Down('a')))
        );
        Ok(())
    }


    // Regression tests for the event reading API.
    //
    // All of these are about *when* a read returns, which is where the module has
    // historically broken: a timeout that never fired, a `try_read` that blocked,
    // and a dead source that reported "nothing" forever, turning caller loops into
    // a 100% CPU spin.

    /// A read with a deadline must return when the deadline expires, not when the
    /// next byte arrives.
    #[test]
    #[serial]
    fn timed_read_returns_at_the_deadline() -> std::io::Result<()> {
        let pty = PtyRaw::new();
        let mut reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

        let start = Instant::now();
        assert_eq!(reader.read(Duration::from_millis(100))?, None);
        let elapsed = start.elapsed();

        assert!(
            elapsed >= Duration::from_millis(90),
            "returned before the deadline: {elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(2),
            "overshot the deadline: {elapsed:?}"
        );
        Ok(())
    }

    /// `try_read` is the non-blocking call: an idle terminal returns `Ok(None)`
    /// immediately.
    #[test]
    #[serial]
    fn try_read_does_not_wait() -> std::io::Result<()> {
        let pty = PtyRaw::new();
        let mut reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

        let start = Instant::now();
        assert_eq!(reader.try_read()?, None);
        assert!(
            start.elapsed() < Duration::from_millis(100),
            "try_read waited: {:?}",
            start.elapsed()
        );
        Ok(())
    }

    /// A source that has gone away must report an error. Returning `Ok(None)`
    /// would make the canonical caller loop
    /// (`loop { if find(..)?.is_some() { .. } }`) spin forever.
    #[test]
    #[serial]
    fn dead_source_reports_an_error() -> std::io::Result<()> {
        let pty = PtyRaw::try_open()?;
        let mut reader = EventReader::try_with(pty.try_clone_to_owned()?)?;
        drop(pty);

        assert!(reader.read(Duration::from_secs(1)).is_err());
        assert!(reader.try_read().is_err());
        Ok(())
    }

    /// An idle loop that keeps asking with a timeout must cost (almost) no CPU:
    /// one wake-up per timeout, not a spin.
    #[test]
    #[serial]
    fn idle_polling_loop_does_not_spin() -> std::io::Result<()> {
        /// This process's user + system time, in clock ticks (10ms on Linux).
        fn cpu_ticks() -> u64 {
            let stat = std::fs::read_to_string("/proc/self/stat").expect("no /proc/self/stat");
            let after_comm = &stat[stat.rfind(')').expect("malformed stat") + 1..];
            let fields: Vec<&str> = after_comm.split_whitespace().collect();
            // After the comm field: state, ppid, pgrp, session, tty, tpgid, flags,
            // minflt, cminflt, majflt, cmajflt, utime, stime, ...
            fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap()
        }

        let pty = PtyRaw::new();
        let mut reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

        let before = cpu_ticks();
        let start = Instant::now();
        let mut iterations = 0u32;
        while start.elapsed() < Duration::from_millis(400) {
            assert_eq!(reader.poll(Duration::from_millis(50), |_| false)?, None);
            iterations += 1;
        }
        let used_ms = (cpu_ticks() - before) * 10;

        assert!(iterations >= 4, "polled too rarely: {iterations}");
        assert!(
            used_ms < 200,
            "burned {used_ms}ms of CPU over {:?} of idling",
            start.elapsed()
        );
        Ok(())
    }

    /// Skipped events are put back, in order, even when the wait ends in an error.
    #[test]
    #[serial]
    fn skipped_events_survive_an_error() -> std::io::Result<()> {
        let (reader_fd, mut writer) = UnixStream::pair()?;
        let mut source = EventReader::try_with(reader_fd.into())?;

        writer.write_all(b"abc")?;
        // EOF after `abc`: the three events are decoded and rejected, then the
        // source fails on the next read.
        writer.shutdown(Shutdown::Write)?;

        // The rejected events are still queued, in one piece and in order.
        assert_eq!(
            source.try_read()?,
            Some(ansi::Event::from(ansi::KeyEvent::Down('a')))
        );
        assert_eq!(
            source.try_read()?,
            Some(ansi::Event::from(ansi::KeyEvent::Down('b')))
        );
        assert_eq!(
            source.try_read()?,
            Some(ansi::Event::from(ansi::KeyEvent::Down('c')))
        );
        Ok(())
    }
}
