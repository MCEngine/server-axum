//! Counts requests per caller in fixed windows.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::util::clock::Timestamp;

/// Every count is dropped when the window rolls over, so memory never grows past the
/// callers of one window.
pub struct WindowLimiter {
    limit: u32,
    window_ms: i64,
    window: Mutex<Window>,
}

#[derive(Default)]
struct Window {
    start: i64,
    counts: HashMap<String, u32>,
}

impl WindowLimiter {
    pub fn new(limit: u32, window_ms: i64) -> Self {
        Self { limit, window_ms, window: Mutex::default() }
    }

    /// Counts one request, or answers after how many seconds to try again.
    pub fn take(&self, caller: &str, now: Timestamp) -> Result<(), i64> {
        let now = now.millis();
        let mut window = self.window.lock().unwrap_or_else(PoisonError::into_inner);
        if now - window.start >= self.window_ms {
            *window = Window { start: now - now % self.window_ms, counts: HashMap::new() };
        }
        let used = window.counts.entry(caller.to_owned()).or_default();
        *used = used.saturating_add(1);
        if *used <= self.limit {
            return Ok(());
        }
        let left = window.start + self.window_ms - now;
        Err(((left + 999) / 1000).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_past_the_limit_and_forgets_every_count_when_the_window_rolls() {
        let at = |text| Timestamp::parse(text).unwrap();
        let limiter = WindowLimiter::new(2, 60_000);
        let now = at("2026-01-01T00:00:10Z");
        assert_eq!(limiter.take("a", now), Ok(()));
        assert_eq!(limiter.take("a", now), Ok(()));
        assert_eq!(limiter.take("a", now), Err(50));
        assert_eq!(limiter.take("b", now), Ok(()));
        assert_eq!(limiter.take("a", at("2026-01-01T00:01:00Z")), Ok(()));
    }
}
