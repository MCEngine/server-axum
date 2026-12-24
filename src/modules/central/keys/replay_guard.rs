//! Refuses a signed request that is stale, from the future, or already seen.

use std::collections::{HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};

use crate::util::clock::Timestamp;

/// Accepts a timestamp within the window around now, and remembers each nonce for twice as
/// long; after that the timestamp alone refuses a replay. Expired nonces go as new ones
/// come, so memory is bounded by the requests of one window, which the rate limit bounds.
pub struct ReplayGuard {
    window_ms: i64,
    seen: Mutex<Seen>,
}

#[derive(Default)]
struct Seen {
    nonces: HashSet<String>,
    /// The same nonces with when they expire, the oldest first.
    expiring: VecDeque<(i64, String)>,
}

impl ReplayGuard {
    pub fn new(window_ms: i64) -> Self {
        Self { window_ms, seen: Mutex::default() }
    }

    /// Whether the request is fresh and its nonce new. It records the nonce.
    pub fn admit(&self, key_id: &str, nonce: &str, timestamp: i64, now: Timestamp) -> bool {
        let now = now.millis();
        if (now - timestamp).abs() > self.window_ms {
            return false;
        }
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        while let Some((expires, _)) = seen.expiring.front() {
            if *expires > now {
                break;
            }
            if let Some((_, nonce)) = seen.expiring.pop_front() {
                seen.nonces.remove(&nonce);
            }
        }
        let id = format!("{key_id}:{nonce}");
        if !seen.nonces.insert(id.clone()) {
            return false;
        }
        seen.expiring.push_back((now + 2 * self.window_ms, id));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admits_a_fresh_nonce_once_and_refuses_stale_or_future_timestamps() {
        let guard = ReplayGuard::new(60_000);
        let now = Timestamp::parse("2026-01-01T00:00:00Z").unwrap();
        let sent = now.millis();
        assert!(guard.admit("k", "nonce-aaaaaaaaaaaaaa", sent, now));
        assert!(!guard.admit("k", "nonce-aaaaaaaaaaaaaa", sent, now));
        assert!(guard.admit("other", "nonce-aaaaaaaaaaaaaa", sent, now));
        assert!(!guard.admit("k", "nonce-bbbbbbbbbbbbbb", sent - 61_000, now));
        assert!(!guard.admit("k", "nonce-cccccccccccccc", sent + 61_000, now));
    }

    #[test]
    fn forgets_a_nonce_when_its_timestamp_is_stale() {
        let guard = ReplayGuard::new(60_000);
        let start = Timestamp::parse("2026-01-01T00:00:00Z").unwrap();
        assert!(guard.admit("k", "a", start.millis(), start));
        let later = start.plus_seconds(120);
        assert!(guard.admit("k", "b", later.millis(), later));
        assert_eq!(guard.seen.lock().unwrap().nonces.len(), 1);
    }
}
