//! A single process-wide input source.
//!
//! [`events`] returns a cheap, copyable [`Events`] handle backed by one shared
//! [`EventListener`]. This is the usual way for an application to read input:
//! there is only ever one listener, so every part of the program reads from the
//! same queue. Take an [`EventsLock`] to hold the lock across several reads.
//!
//! The free functions [`event`], [`event_until`] and [`poll_event`] are
//! shorthands for the common single-call cases.

use std::cell::RefCell;
use std::io;
use std::ops::Deref;
use std::sync::{OnceLock, ReentrantLock, ReentrantLockGuard};
use std::time::Duration;
use ansi::Event;
use crate::{EventListener, Waker};

/// Returns the process-wide [`EventListener`].
///
/// Cheap to call; every call returns a handle to the same global listener,
/// which is shared behind a reentrant lock.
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

/// Blocks until the next event is available and returns it.
///
/// Shorthand for [`events().read()`](Events::read).
pub fn event() -> io::Result<Event> {
    events().read()
}

/// Blocks until an event is available or `timeout` elapses.
///
/// Returns `Ok(None)` if the timeout expires first. Shorthand for
/// [`events().read_until(timeout)`](Events::read_until).
pub fn event_until(timeout: Option<Duration>) -> io::Result<Option<Event>> {
    events().read_until(timeout)
}

/// Waits for events up to `timeout` (`None` blocks indefinitely).
///
/// Returns `Ok(true)` if events are ready, `Ok(false)` on timeout. Shorthand
/// for [`events().poll(timeout)`](Events::poll).
pub fn poll_event(timeout: Option<Duration>) -> io::Result<bool> {
    events().poll(timeout)
}

/// A cheap, copyable handle to the process-wide [`EventListener`].
///
/// Every `Events` value refers to the same listener. The [`read`](Events::read),
/// [`read_until`](Events::read_until) and [`poll`](Events::poll) methods take
/// the lock per call; use [`lock`](Events::lock) to hold it across several.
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

    /// A handle that wakes a blocked [`read`](Self::read) or
    /// [`poll`](Self::poll) from another thread.
    #[must_use]
    pub fn waker(&self) -> Waker {
        self.inner.lock().borrow().waker()
    }

    /// Block until an event is available.
    pub fn read(&self) -> io::Result<Event> {
        self.with(EventListener::read)
    }

    /// Block until an event is available, or until `timeout` elapses.
    pub fn read_until(&self, timeout: Option<Duration>) -> io::Result<Option<Event>> {
        self.with(|listener| listener.read_until(timeout))
    }

    /// Wait for events up to `timeout` (`None` blocks indefinitely).
    pub fn poll(&self, timeout: Option<Duration>) -> io::Result<bool> {
        self.with(|listener| listener.poll(timeout))
    }

    /// Runs `f` against the shared listener, rebuilding it if it reports the
    /// terminal has hung up. `EventListener` deliberately latches `closed`
    /// after a hang-up, but a process-wide singleton must not stay wedged
    /// forever by a transient EOF — the next call gets a fresh listener.
    fn with<R>(&self, f: impl FnOnce(&mut EventListener) -> io::Result<R>) -> io::Result<R> {
        let listener = self.inner.lock();
        let result = f(&mut listener.borrow_mut());

        if matches!(&result, Err(e) if e.kind() == io::ErrorKind::UnexpectedEof)
            && let Ok(fresh) = EventListener::new()
        {
            *listener.borrow_mut() = fresh;
        }

        result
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

    /// A handle that wakes a blocked [`read`](Self::read) or
    /// [`poll`](Self::poll) from another thread.
    #[must_use]
    pub fn waker(&self) -> Waker {
        self.inner.borrow().waker()
    }
}

impl Deref for EventsLock<'_> {
    type Target = RefCell<EventListener>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
