//! Every statement of the MCAchievement family.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// How far an account is with one achievement in one scope, such as a realm.
#[derive(Debug, Deserialize)]
pub struct ProgressRecord {
    pub achievement_id: String,
    pub scope: String,
    pub amount: i64,
    pub unlocked_at: Option<Timestamp>,
}

/// An achievement as the plugin wrote it, JSON that only the plugin reads.
#[derive(Deserialize, Serialize)]
pub struct Definition {
    pub id: String,
    pub definition: String,
}

pub async fn definitions(db: &Db) -> Result<Vec<Definition>, Error> {
    db.fetch_all(sql("select id, definition from mcachievement_definitions order by id")).await
}

pub async fn save_definition(db: &Db, row: Definition, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcachievement_definitions")
        .set("id", row.id)
        .set("definition", row.definition)
        .set("updated_at", at)
        .or_update(&["id"], &["definition", "updated_at"]);
    db.execute(row).await.map(drop)
}

/// Forgets an achievement and what every account has of it.
pub async fn delete_definition(db: &Db, id: &str) -> Result<(), Error> {
    let tx = db.begin().await?;
    tx.execute(sql("delete from mcachievement_progress where achievement_id = ?").bind(id)).await?;
    tx.execute(sql("delete from mcachievement_definitions where id = ?").bind(id)).await?;
    tx.commit().await
}

pub async fn list(db: &Db, owner: &AccountKey) -> Result<Vec<ProgressRecord>, Error> {
    let query = "select achievement_id, scope, amount, unlocked_at from mcachievement_progress \
        where account_type = ? and account_uuid = ? order by achievement_id, scope";
    db.fetch_all(sql(query).bind(&owner.account_type).bind(&owner.account_uuid)).await
}

pub async fn delete_progress(db: &Db, owner: &AccountKey, id: &str, scope: &str) -> Result<(), Error> {
    let query = "delete from mcachievement_progress \
        where account_type = ? and account_uuid = ? and achievement_id = ? and scope = ?";
    let row = sql(query).bind(&owner.account_type).bind(&owner.account_uuid).bind(id).bind(scope);
    db.execute(row).await.map(drop)
}

/// Adds records to those of an account and drops none. What two servers know of one
/// achievement ends as the higher amount and the earlier moment. Run it in a transaction
/// that holds the account.
pub async fn merge(db: &Db, owner: &AccountKey, records: Vec<ProgressRecord>, at: Timestamp) -> Result<(), Error> {
    let stored = list(db, owner).await?;
    let stored: HashMap<_, _> =
        stored.iter().map(|record| ((record.achievement_id.as_str(), record.scope.as_str()), record)).collect();
    for record in records {
        let (mut amount, mut unlocked_at) = (record.amount, record.unlocked_at);
        if let Some(stored) = stored.get(&(record.achievement_id.as_str(), record.scope.as_str())) {
            amount = amount.max(stored.amount);
            unlocked_at = unlocked_at.into_iter().chain(stored.unlocked_at).min();
        }
        let row = insert("mcachievement_progress")
            .set("account_type", &owner.account_type)
            .set("account_uuid", &owner.account_uuid)
            .set("achievement_id", record.achievement_id)
            .set("scope", record.scope)
            .set("amount", amount)
            .set("unlocked_at", unlocked_at)
            .set("updated_at", at)
            .or_update(
                &["account_type", "account_uuid", "achievement_id", "scope"],
                &["amount", "unlocked_at", "updated_at"],
            );
        db.execute(row).await?;
    }
    Ok(())
}
