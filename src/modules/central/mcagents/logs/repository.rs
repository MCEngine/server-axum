//! Every statement about the log.

use serde::{Deserialize, Serialize};

use super::super::Owner;
use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

#[derive(Deserialize, Serialize)]
pub struct Log {
    id: i64,
    account_type: String,
    account_uuid: String,
    platform_id: i64,
    model_id: String,
    chat_history: String,
    token_total_usage: i64,
    created_at: Timestamp,
}

pub struct NewLog {
    pub owner: Owner,
    pub platform_id: i64,
    pub model_id: String,
    pub chat_history: String,
    pub token_total_usage: i64,
}

const LOG: &str = "select id, account_type, account_uuid, platform_id, model_id, chat_history, token_total_usage, \
                   created_at from mcagents_logs";

/// Adds an entry and answers it with its number.
pub async fn add(db: &Db, new: NewLog, at: Timestamp) -> Result<Log, Error> {
    let row = insert("mcagents_logs")
        .set("account_type", new.owner.account_type)
        .set("account_uuid", new.owner.account_uuid)
        .set("platform_id", new.platform_id)
        .set("model_id", new.model_id)
        .set("chat_history", new.chat_history)
        .set("token_total_usage", new.token_total_usage)
        .set("created_at", at);
    let id = db.insert_serial(row).await?;
    db.fetch_one(sql(LOG).push(" where id = ?").bind(id)).await
}

/// The newest entries of an account.
pub async fn newest(db: &Db, owner: &Owner, limit: i64) -> Result<Vec<Log>, Error> {
    let query = sql(LOG).push(" where account_type = ? and account_uuid = ? order by id desc limit ?");
    db.fetch_all(query.bind(&owner.account_type).bind(&owner.account_uuid).bind(limit)).await
}
