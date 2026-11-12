use ansi::Event;
use std::io;
use std::os::fd::OwnedFd;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use parking_lot::{ArcMutexGuard, Mutex, RawMutex};
use utils::Timeout;
use super::*;

pub fn events() -> Events {
    static INSTANCE: OnceLock<Events> = OnceLock::new();

    INSTANCE.get_or_try_init(Events::try_new).unwrap().clone()
}

/// A cloneable event reader.
///
/// Every clone shares one source: one thread waits on the terminal at a time,
/// and an event is delivered to exactly one caller.
#[derive(Clone)]
pub struct Events {
    inner: Arc<Mutex<EventReader>>,
    waker: Waker,
}

impl Events {
    pub fn try_new() -> io::Result<Self> {
        Ok(Self::from(EventReader::try_new()?))
    }

    pub fn try_with(fd: OwnedFd) -> io::Result<Self> {
        Ok(Self::from(EventReader::try_with(fd)?))
    }

    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    pub fn wait(
        &mut self,
        timeout: impl Into<Option<Duration>>,
        mut predicate: impl FnMut(&Event) -> bool,
    ) -> io::Result<bool> {
        self.inner.lock().wait(timeout, predicate)
    }

    /// Polls for availability of an event matching `filter`.
    ///
    /// When `timeout` is `None`, this call blocks indefinitely. Events rejected by `filter` are
    /// retained so a later call can still return them. Use the same filter with [`Self::read`] if
    /// the follow-up read should consume the event that made this method return `true`.
    pub fn poll(&self, duration: impl Into<Option<Duration>>, mut predicate: impl FnMut(&Event) -> bool) -> io::Result<Option<Event>> {
        let (mut reader, timeout) = if let Some(duration) = duration.into() {
            let timeout = Timeout::new(duration);
            if let Some(reader) = self.inner.try_lock_for(duration) {
                (reader, timeout.remaining())
            } else {
                return Ok(None);
            }
        } else {
            (self.inner.lock(), None)
        };
        reader.poll(timeout, predicate)
    }

    pub fn read(&self, duration: impl Into<Option<Duration>>,) ->  io::Result<Option<Event>> {
        self.inner.lock().read(duration)
    }

    pub fn try_read(&self) -> io::Result<Option<Event>> {
        self.inner.lock().try_read()
    }

    pub fn pump(&self) -> io::Result<usize> {
        self.inner.lock().pump()
    }

    pub fn pop(&self) -> Option<Event> {
        self.inner.lock().pop()
    }

    pub fn pop_first(&self, f: &mut impl FnMut(&Event) -> bool) -> Option<Event> {
        self.inner.lock().pop_first(f)
    }

    pub fn drain(&self) -> io::Result<Drain> {
        let mut events = self.inner.lock_arc();
        Ok(Drain {
            n: events.pump()?,
            events
        })
    }

    pub fn len(&self) -> usize {
       self.inner.lock().len()
    }
}

impl From<EventReader> for Events {
    fn from(value: EventReader) -> Self {
        Self {
            waker: value.waker(),
            inner: Arc::new(Mutex::new(value))
        }
    }
}

pub struct Drain {
    events: ArcMutexGuard<RawMutex, EventReader>,
    n: usize,
}

impl Iterator for Drain {
    type Item = Event;
    fn next(&mut self) -> Option<Event> {
        if self.n == 0 { return None; }
        self.n -= 1;
        self.events.pop()
    }
    fn size_hint(&self) -> (usize, Option<usize>) { (self.n, Some(self.n)) }
}
impl ExactSizeIterator for Drain {}
#[cfg(test)]
mod tests {
    use std::io::Write;
    use serial_test::serial;
    use crate::pty::pty;
    use super::*;


    impl IntoIterator for Events {
        type Item = Event;
        type IntoIter = Drain;
        fn into_iter(self) -> Self::IntoIter {
            self.drain().unwrap()
        }
    }
    #[test]
    #[serial]
    fn reads_the_evesnt_that_arrives() -> io::Result<()> {
        let mut events = Events::try_new()?;

        pty().write_all(b"a")?;
        let a = events.into_iter();
        pty().write_all(b"xxy")?;
        dbg!(a.into_iter().collect::<Vec<_>>());

        Ok(())
    }
}