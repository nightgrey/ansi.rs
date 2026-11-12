use std::time::{Duration, Instant};

/// Timeout
///
/// Fluently create- and convertable from and to a [`Duration`] or [`Instant`].
#[derive(Debug, Clone, Copy)]
pub struct Timeout {
    start: Instant,
    duration: Option<Duration>,
}

impl Timeout {
    pub fn zero() -> Self {
        Self::new(Duration::ZERO)
    }
    pub fn none() -> Timeout {
        Self::new(None)
    }

    /// Creates a timeout from now with the given duration.
    pub fn new(duration: impl Into<Option<Duration>>) -> Self {
        Self {
            duration: duration.into(),
            start: Instant::now(),
        }
    }

    /// Creates a timeout from now with the duration from now to the given instant.
    pub fn until(instant: impl Into<Option<Instant>>) -> Self {
        let start = Instant::now();
        let duration = instant.into().map(|i| i.duration_since(start));
        Self {
            duration,
            start: Instant::now(),
        }
    }

    pub fn from_millis(duration: u64) -> Self {
        Self {
            duration: Duration::from_millis(duration).into(),
            start: Instant::now(),
        }
    }

    pub fn with_start(mut self, start: Instant) -> Self {
        self.start = start;
        self
    }

    pub fn with_duration(mut self, duration: Option<Duration>) -> Self {
        self.duration = duration;
        self
    }

    /// Returns whether the timeout has elapsed, or false when it has no duration.
    pub fn has_elapsed(&self) -> bool {
        self.duration
            .map(|timeout| self.start.elapsed() >= timeout)
            .unwrap_or(false)
    }

    pub fn has_remaining(&self) -> bool {
        !self.has_elapsed()
    }

    
    pub fn remaining(&self) -> Option<Duration> {
        self.duration
            .map(|duration| duration.saturating_sub(self.start.elapsed()))
    }

    pub fn remaining_or(&self, or: Duration) -> Duration {
        self.remaining().unwrap_or(or)
    }

    pub fn remaining_or_zero(&self) -> Duration {
        self.remaining_or(Duration::ZERO)
    }

    pub fn total(&self) -> Option<Duration> {
        self.duration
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

    pub fn end_or_now(&self) -> Instant {
        self.end().unwrap_or(Instant::now())
    }
}

impl Default for Timeout {
    fn default() -> Self {
        Self {
            duration: None,
            start: Instant::now(),
        }
    }
}

impl From<Duration> for Timeout {
    fn from(value: Duration) -> Self {
        Self::new(value)
    }
}

impl From<Option<Duration>> for Timeout {
    fn from(value: Option<Duration>) -> Self {
        Self::new(value)
    }
}
impl From<Instant> for Timeout {
    fn from(value: Instant) -> Self {
        Self::until(value)
    }
}
impl From<Option<Instant>> for Timeout {
    fn from(value: Option<Instant>) -> Self {
        Self::until(value)
    }
}
impl From<Timeout> for Duration {
    fn from(value: Timeout) -> Self {
        value.remaining_or_zero()
    }
}

impl From<Timeout> for Instant {
    fn from(value: Timeout) -> Self {
        value.end_or_now()
    }
}