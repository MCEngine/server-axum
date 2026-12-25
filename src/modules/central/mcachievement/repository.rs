//! Every statement of the MCAchievement family.

use std::collections::HashMap;

use serde::Deserialize;

use crate::db::{Db, Error, insert, sql};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// How far an account is with one achievement.
#[derive(Debug, Deserialize)]
pub struct ProgressRecord {
    pub achievement_id: String,
    pub tier: i64,
    pub unlocked_at: Option<Timestamp>,
}

pub async fn list(db: &Db, owner: &AccountKey) -> Result<Vec<ProgressRecord>, Error> {
    let query = "select achievement_id, tier, unlocked_at from mcachievement_progress \
        where account_type = ? and account_uuid = ? order by achievement_id";
    db.fetch_all(sql(query).bind(&owner.account_type).bind(&owner.account_uuid)).await
}

/// Adds records to those of an account and drops none. What two servers know of one
/// achievement ends as the higher tier and the earlier moment. Run it in a transaction
/// that holds the account.
pub async fn merge(db: &Db, owner: &AccountKey, records: Vec<ProgressRecord>, at: Timestamp) -> Result<(), Error> {
    let stored = list(db, owner).await?;
    let stored: HashMap<_, _> = stored.iter().map(|record| (record.achievement_id.as_str(), record)).collect();
    for record in records {
        let (mut tier, mut unlocked_at) = (record.tier, record.unlocked_at);
        if let Some(stored) = stored.get(record.achievement_id.as_str()) {
            tier = tier.max(stored.tier);
            unlocked_at = unlocked_at.into_iter().chain(stored.unlocked_at).min();
        }
        let row = insert("mcachievement_progress")
            .set("account_type", &owner.account_type)
            .set("account_uuid", &owner.account_uuid)
            .set("achievement_id", record.achievement_id)
            .set("tier", tier)
            .set("unlocked_at", unlocked_at)
            .set("updated_at", at)
            .or_update(&["account_type", "account_uuid", "achievement_id"], &["tier", "unlocked_at", "updated_at"]);
        db.execute(row).await?;
    }
    Ok(())
}
