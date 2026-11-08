use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct Timeout {
    duration: Option<Duration>,
    start: Instant,
}

impl Timeout {
    pub fn empty() -> Self {
        Self {
            duration: None,
            start: Instant::now(),
        }
    }
    pub fn new(duration: impl Into<Option<Duration>>) -> Self {
        Self {
            duration: duration.into(),
            start: Instant::now(),
        }
    }

    pub fn from_millis(duration: u64) -> Self {
        Self {
            duration: Duration::from_millis(duration).into(),
            start: Instant::now(),
        }
    }

    pub fn starts_at(mut self, start: Instant) -> Self {
        self.start = start;
        self
    }

    pub fn disable(&mut self) -> Option<Duration> {
        self.duration.take()
    }

    pub fn has_elapsed(&self) -> bool {
        self.duration
            .map(|timeout| self.start.elapsed() >= timeout)
            .unwrap_or(false)
    }

    pub fn remaining(&self) -> Option<Duration> {
        self.duration
            .map(|duration| duration.saturating_sub(self.start.elapsed()))
    }

    pub fn remaining_or(&self, or: Duration) -> Duration {
        self.remaining().unwrap_or(or)
    }

    pub fn remaining_or_zero(&self) -> Duration {
        self.remaining().unwrap_or_default()
    }

    pub fn start(&self) -> Instant {
        self.start
    }

    pub fn end(&self) -> Option<Instant> {
        self.duration.map(|duration| self.start + duration)
    }

    pub fn end_or(&self, or: Instant) -> Instant {
        self.end().unwrap_or(or)
    }
}

impl From<Duration> for Timeout {
    fn from(value: Duration) -> Self {
        Self::new(value)
    }
}

impl From<Timeout> for Duration {
    fn from(value: Timeout) -> Self {
        value.remaining_or_zero()
    }
}
