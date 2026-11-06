use crate::EventReader;
use ansi::Event;
use derive_more::{Deref, DerefMut};
use std::io;
use std::sync::OnceLock;
use std::time::Duration;

/// The process-wide event reader.
///
/// Every clone shares one source: one thread waits on the terminal at a time,
/// and an event is delivered to exactly one caller.
#[derive(Deref, DerefMut, Clone)]
#[repr(transparent)]
pub struct Events {
    inner: EventReader,
}

pub fn try_events() -> io::Result<Events> {
    static INSTANCE: OnceLock<EventReader> = OnceLock::new();

    Ok(Events {
        inner: INSTANCE
            .get_or_try_init(EventReader::try_new)
            .map(Clone::clone)?,
    })
}

/// Returns the process-wide event reader.
///
/// # Panics
///
/// Panics if the terminal input cannot be initialised. Use
/// [`try_events`] when that is a possibility worth handling.
pub fn events() -> Events {
    try_events().expect("failed to initialise the terminal event reader")
}

pub fn poll(
    duration: impl Into<Option<Duration>>,
    pred: impl FnMut(&Event) -> bool,
) -> io::Result<Option<Event>> {
    events().poll(duration, pred)
}

pub fn read(duration: impl Into<Option<Duration>>) -> io::Result<Option<Event>> {
    events().read(duration)
}

pub fn try_read() -> io::Result<Option<Event>> {
    events().try_read()
}

pub fn find(
    duration: impl Into<Option<Duration>>,
    pred: impl FnMut(&Event) -> bool,
) -> io::Result<Option<Event>> {
    events().find(duration, pred)
}

pub fn try_find(pred: impl FnMut(&Event) -> bool) -> io::Result<Option<Event>> {
    events().try_find(pred)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use super::*;
    use crate::EventSource;
    use crate::pty::PtyRaw;
    use serial_test::serial;
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    use std::time::Instant;
    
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
        let reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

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
        let reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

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
        let reader = EventReader::try_with(pty.try_clone_to_owned()?)?;
        drop(pty);

        assert!(reader.read(Duration::from_secs(1)).is_err());
        assert!(reader.try_read().is_err());
        Ok(())
    }

    /// An idle loop that keeps asking with a timeout must cost (almost) no CPU:
    /// one wake-up per timeout, not a spin.
    #[cfg(target_os = "linux")]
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
        let reader = EventReader::try_with(pty.try_clone_to_owned()?)?;

        let before = cpu_ticks();
        let start = Instant::now();
        let mut iterations = 0u32;
        while start.elapsed() < Duration::from_millis(400) {
            assert_eq!(reader.find(Duration::from_millis(50), |_| false)?, None);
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
        let mut source = EventSource::try_with(reader_fd.into())?;

        writer.write_all(b"abc")?;
        // EOF after `abc`: the three events are decoded and rejected, then the
        // source fails on the next read.
        writer.shutdown(Shutdown::Write)?;
        assert!(source.find(Duration::ZERO, |_| false).is_err());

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
