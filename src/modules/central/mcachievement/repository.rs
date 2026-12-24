//! Every statement of the MCAchievement family.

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

/// Replaces every record of an account. Run it in a transaction that holds the account.
pub async fn replace(db: &Db, owner: &AccountKey, records: &[ProgressRecord], at: Timestamp) -> Result<(), Error> {
    let old = sql("delete from mcachievement_progress where account_type = ? and account_uuid = ?");
    db.execute(old.bind(&owner.account_type).bind(&owner.account_uuid)).await?;
    for record in records {
        let row = insert("mcachievement_progress")
            .set("account_type", &owner.account_type)
            .set("account_uuid", &owner.account_uuid)
            .set("achievement_id", &record.achievement_id)
            .set("tier", record.tier)
            .set("unlocked_at", record.unlocked_at)
            .set("updated_at", at);
        db.execute(row).await?;
    }
    Ok(())
}
