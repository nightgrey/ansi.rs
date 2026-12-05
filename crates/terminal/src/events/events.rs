use crate::{Drain, EventHandler};
use ansi::Event;
use std::io;
use std::sync::OnceLock;
use std::time::Duration;

pub fn events() -> EventHandler {
    static INSTANCE: OnceLock<EventHandler> = OnceLock::new();

    INSTANCE
        .get_or_try_init(EventHandler::try_new)
        .unwrap()
        .clone()
}

pub fn poll(
    duration: impl Into<Option<Duration>>,
    mut predicate: impl FnMut(&Event) -> bool,
) -> io::Result<Option<Event>> {
    events().poll(duration, predicate)
}

pub fn wait(
    timeout: impl Into<Option<Duration>>,
    mut predicate: impl FnMut(&Event) -> bool,
) -> io::Result<bool> {
    events().wait(timeout, predicate)
}

pub fn read(duration: impl Into<Option<Duration>>) -> io::Result<Option<Event>> {
    events().read(duration)
}

pub fn try_read() -> io::Result<Option<Event>> {
    events().try_read()
}

pub fn pop() -> Option<Event> {
    events().pop()
}

pub fn pop_first(f: &mut impl FnMut(&Event) -> bool) -> Option<Event> {
    events().pop_first(f)
}

pub fn drain() -> io::Result<Drain> {
    events().drain()
}

pub fn drain_with(mut f: impl FnMut(Event)) -> io::Result<()> {
    events().drain_with(f)
}
