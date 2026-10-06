use std::cell::RefCell;
use std::io;
use std::ops::Deref;
use std::sync::{OnceLock, ReentrantLock, ReentrantLockGuard};
use std::time::Duration;
use ansi::Event;
use crate::EventListener;

/// The process-wide [`EventListener`] listener.
///
/// Cheap to construct; all handles share one global listener behind a
/// reentrant lock. Prefer this over [`EventListener::new`] so the input side of the terminal has a single owner.
///
/// # Panics
///
/// Panics if the terminal cannot be opened on first use.
///
/// # Examples
///
/// ```ignore
/// use ansi::{Event, Key, KeyEventKind, Meta};
/// use terminal::events;
///
/// let events = events().lock();
/// loop {
///     if let Event::Key(k) = events.read()?
///         && k.kind == KeyEventKind::Down
///         && k.key == Key::Char('c')
///         && k.meta.contains(Meta::Ctrl)
///     {
///         break;
///     }
/// }
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn events() -> Events {
    static EVENTS: OnceLock<ReentrantLock<RefCell<EventListener>>> = OnceLock::new();

    Events {
        inner: EVENTS.get_or_init(|| {
            ReentrantLock::new(RefCell::new(EventListener::new().expect("failed to open tty")))
        }),
    }
}

pub fn event() -> io::Result<Event> {
    events().read()
}

pub fn event_until(timeout: Option<Duration>) -> io::Result<Option<Event>> {
    events().read_until(timeout)
}


pub fn poll_event(timeout: Option<Duration>) -> io::Result<bool> {
    events().poll(timeout)
}

/// A cheap, copyable handle to the process-wide [`EventListener`] listener.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct Events {
    inner: &'static ReentrantLock<RefCell<EventListener>>,
}

impl Events {
    /// Locks the shared listener for the duration of a read/poll.
    pub fn lock(&self) -> EventsLock<'static> {
        EventsLock {
            inner: self.inner.lock(),
        }
    }

    /// Block until an event is available.
    pub fn read(&self) -> io::Result<Event> {
        self.lock().read()
    }

    /// Block until an event is available, or until `timeout` elapses.
    pub fn read_until(&self, timeout: Option<Duration>) -> io::Result<Option<Event>> {
        self.lock().borrow_mut().read_until(timeout)
    }

    /// Wait for events up to `timeout` (`None` blocks indefinitely).
    pub fn poll(&self, timeout: Option<Duration>) -> io::Result<bool> {
        self.lock().borrow_mut().poll(timeout)
    }
}

/// The guard returned by [`Events::lock`]: the shared listener is
/// reachable through [`read`](Self::read), [`read_until`](Self::read_until)
/// and [`poll`](Self::poll).
#[repr(transparent)]
#[derive(Debug)]
pub struct EventsLock<'a> {
    inner: ReentrantLockGuard<'a, RefCell<EventListener>>,
}

impl EventsLock<'_> {
    /// Block until an event is available.
    pub fn read(&self) -> io::Result<Event> {
        self.inner.borrow_mut().read()
    }

    /// Block until an event is available, or until `timeout` elapses.
    pub fn read_until(&self, timeout: Option<Duration>) -> io::Result<Option<Event>> {
        self.inner.borrow_mut().read_until(timeout)
    }

    /// Wait for events up to `timeout` (`None` blocks indefinitely).
    pub fn poll(&self, timeout: Option<Duration>) -> io::Result<bool> {
        self.inner.borrow_mut().poll(timeout)
    }
}

impl Deref for EventsLock<'_> {
    type Target = RefCell<EventListener>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
