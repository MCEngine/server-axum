//! How many artifacts are mirrored at once, because each one is in memory while it is checked.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::error::{Error, Result};

const MAX_RUNNING: usize = 6;
const MAX_RUNNING_PER_ACCOUNT: usize = 2;
const RETRY_AFTER_SECONDS: i64 = 30;

/// The account of every mirror that is running.
#[derive(Clone, Default)]
pub struct MirrorSlots(Arc<Mutex<Vec<String>>>);

/// One running mirror. Dropping it makes room for the next.
pub struct MirrorSlot {
    slots: MirrorSlots,
    account_id: String,
}

impl MirrorSlots {
    fn running(&self) -> MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn take(&self, account_id: &str) -> Result<MirrorSlot> {
        let mut running = self.running();
        let own = running.iter().filter(|other| *other == account_id).count();
        if running.len() >= MAX_RUNNING || own >= MAX_RUNNING_PER_ACCOUNT {
            return Err(Error::too_many_requests(RETRY_AFTER_SECONDS));
        }
        running.push(account_id.to_owned());
        Ok(MirrorSlot { slots: self.clone(), account_id: account_id.to_owned() })
    }
}

impl Drop for MirrorSlot {
    fn drop(&mut self) {
        let mut running = self.slots.running();
        if let Some(index) = running.iter().position(|other| *other == self.account_id) {
            running.swap_remove(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_mirrors_two_at_a_time_and_all_of_them_six() {
        let slots = MirrorSlots::default();
        let first = slots.take("a").unwrap();
        let _second = slots.take("a").unwrap();
        assert_eq!(slots.take("a").err().unwrap().code(), Some("rate_limited"));
        drop(first);
        let _others = ["a", "b", "b", "c", "c"].map(|account| slots.take(account).unwrap());
        assert!(slots.take("d").is_err());
    }
}
