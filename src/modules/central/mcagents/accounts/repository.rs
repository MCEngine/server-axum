//! Every statement about keys, selected models, modes and limits.

use serde::{Deserialize, Serialize};

use super::super::Owner;
use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

/// A key as the plugin encrypted it.
#[derive(Deserialize, Serialize)]
pub struct Account {
    account_type: String,
    account_uuid: String,
    platform_id: i64,
    token: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

/// The model an account selected.
#[derive(Deserialize, Serialize)]
pub struct Session {
    account_type: String,
    account_uuid: String,
    platform_id: i64,
    model_id: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

/// How often an account is asked before an AI tool runs.
#[derive(Deserialize, Serialize)]
pub struct Mode {
    account_type: String,
    account_uuid: String,
    agent_mode: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

/// How much an account allows its own AI agents, such as how many work at once.
#[derive(Deserialize, Serialize)]
pub struct Limit {
    limit_name: String,
    amount: i64,
}

pub async fn save_account(db: &Db, owner: &Owner, platform_id: i64, token: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcagents_accounts")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("platform_id", platform_id)
        .set("token", token)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["account_type", "account_uuid", "platform_id"], &["token", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn account(db: &Db, owner: &Owner, platform_id: i64) -> Result<Option<Account>, Error> {
    let query = sql("select account_type, account_uuid, platform_id, token, created_at, updated_at \
                     from mcagents_accounts where account_type = ? and account_uuid = ? and platform_id = ?");
    db.fetch_optional(query.bind(&owner.account_type).bind(&owner.account_uuid).bind(platform_id)).await
}

/// Forgets the key of an account on one platform, or on every platform when none is named.
pub async fn delete_accounts(db: &Db, owner: &Owner, platform_id: Option<i64>) -> Result<(), Error> {
    let delete = match platform_id {
        Some(platform) => {
            sql("delete from mcagents_accounts where platform_id = ? and account_type = ? and account_uuid = ?")
                .bind(platform)
        }
        None => sql("delete from mcagents_accounts where account_type = ? and account_uuid = ?"),
    };
    db.execute(delete.bind(&owner.account_type).bind(&owner.account_uuid)).await.map(drop)
}

pub async fn select_model(
    db: &Db,
    owner: &Owner,
    platform_id: i64,
    model_id: &str,
    at: Timestamp,
) -> Result<(), Error> {
    let row = insert("mcagents_sessions")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("platform_id", platform_id)
        .set("model_id", model_id)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["account_type", "account_uuid"], &["platform_id", "model_id", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn session(db: &Db, owner: &Owner) -> Result<Option<Session>, Error> {
    let query = sql("select account_type, account_uuid, platform_id, model_id, created_at, updated_at \
                     from mcagents_sessions where account_type = ? and account_uuid = ?");
    db.fetch_optional(query.bind(&owner.account_type).bind(&owner.account_uuid)).await
}

pub async fn select_mode(db: &Db, owner: &Owner, agent_mode: &str, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcagents_modes")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("agent_mode", agent_mode)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["account_type", "account_uuid"], &["agent_mode", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn mode(db: &Db, owner: &Owner) -> Result<Option<Mode>, Error> {
    let query = sql("select account_type, account_uuid, agent_mode, created_at, updated_at \
                     from mcagents_modes where account_type = ? and account_uuid = ?");
    db.fetch_optional(query.bind(&owner.account_type).bind(&owner.account_uuid)).await
}

pub async fn save_limit(db: &Db, owner: &Owner, limit_name: &str, amount: i64, at: Timestamp) -> Result<(), Error> {
    let row = insert("mcagents_limits")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("limit_name", limit_name)
        .set("amount", amount)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["account_type", "account_uuid", "limit_name"], &["amount", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn limits(db: &Db, owner: &Owner) -> Result<Vec<Limit>, Error> {
    let query = sql("select limit_name, amount from mcagents_limits \
                     where account_type = ? and account_uuid = ? order by limit_name");
    db.fetch_all(query.bind(&owner.account_type).bind(&owner.account_uuid)).await
}
