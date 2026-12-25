//! Refuses a signed request that is stale, from the future, or already seen.

use std::collections::{HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};

use crate::util::clock::Timestamp;

/// Accepts a timestamp within the window around now, and remembers each nonce for twice as
/// long; after that the timestamp alone refuses a replay. Expired nonces go as new ones
/// come, so memory is bounded by the signed requests of two windows. The nonces are lost at a
/// restart, so no timestamp from before the start is accepted.
pub struct ReplayGuard {
    window_ms: i64,
    start: i64,
    seen: Mutex<Seen>,
}

#[derive(Default)]
struct Seen {
    nonces: HashSet<String>,
    /// The same nonces with when they expire, the oldest first.
    expiring: VecDeque<(i64, String)>,
}

impl ReplayGuard {
    pub fn new(window_ms: i64, start: Timestamp) -> Self {
        Self { window_ms, start: start.millis(), seen: Mutex::default() }
    }

    pub fn is_fresh(&self, timestamp: i64, now: Timestamp) -> bool {
        (now.millis() - timestamp).abs() <= self.window_ms
    }

    /// Answers after how many seconds a request signed before the start can be signed again.
    pub fn after_start(&self, timestamp: i64) -> Result<(), i64> {
        let early = self.start - timestamp;
        if early <= 0 { Ok(()) } else { Err((early + 999) / 1000) }
    }

    /// Whether the request is fresh and its nonce new. It records the nonce.
    pub fn admit(&self, key_id: &str, nonce: &str, timestamp: i64, now: Timestamp) -> bool {
        if !self.is_fresh(timestamp, now) {
            return false;
        }
        let now = now.millis();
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
        let now = Timestamp::parse("2026-01-01T00:00:00Z").unwrap();
        let guard = ReplayGuard::new(60_000, now);
        let sent = now.millis();
        assert!(guard.admit("k", "nonce-aaaaaaaaaaaaaa", sent, now));
        assert!(!guard.admit("k", "nonce-aaaaaaaaaaaaaa", sent, now));
        assert!(guard.admit("other", "nonce-aaaaaaaaaaaaaa", sent, now));
        assert!(!guard.admit("k", "nonce-bbbbbbbbbbbbbb", sent - 61_000, now));
        assert!(!guard.admit("k", "nonce-cccccccccccccc", sent + 61_000, now));
    }

    #[test]
    fn asks_for_a_new_signature_when_the_old_one_is_from_before_the_start() {
        let start = Timestamp::parse("2026-01-01T00:00:00Z").unwrap();
        let guard = ReplayGuard::new(60_000, start);
        assert_eq!(guard.after_start(start.millis()), Ok(()));
        assert_eq!(guard.after_start(start.millis() - 1_500), Err(2));
    }

    #[test]
    fn forgets_a_nonce_when_its_timestamp_is_stale() {
        let start = Timestamp::parse("2026-01-01T00:00:00Z").unwrap();
        let guard = ReplayGuard::new(60_000, start);
        assert!(guard.admit("k", "a", start.millis(), start));
        let later = start.plus_seconds(120);
        assert!(guard.admit("k", "b", later.millis(), later));
        assert_eq!(guard.seen.lock().unwrap().nonces.len(), 1);
    }
}
