//! Every statement about the kinds of work of an account.

use serde::{Deserialize, Serialize};

use super::super::Owner;
use crate::db::{Db, Error, Insert, insert, sql};
use crate::util::clock::Timestamp;

/// What an account chose for one kind of work; `null` where it chose nothing.
#[derive(Deserialize, Serialize)]
pub struct Modality {
    modality: String,
    platform_id: Option<i64>,
    model_id: Option<String>,
    is_on: Option<bool>,
}

const KEY: &[&str] = &["account_type", "account_uuid", "modality"];

fn row(owner: &Owner, modality: &str, at: Timestamp) -> Insert {
    insert("mcagents_modalities")
        .set("account_type", &owner.account_type)
        .set("account_uuid", &owner.account_uuid)
        .set("modality", modality)
        .set("created_at", at)
        .set("updated_at", at)
}

/// Chooses a model and leaves the switch as it is.
pub async fn select_model(
    db: &Db,
    owner: &Owner,
    modality: &str,
    platform_id: i64,
    model_id: &str,
    at: Timestamp,
) -> Result<(), Error> {
    let row = row(owner, modality, at)
        .set("platform_id", platform_id)
        .set("model_id", model_id)
        .or_update(KEY, &["platform_id", "model_id", "updated_at"]);
    db.execute(row).await.map(drop)
}

/// Switches a kind of work and leaves its model as it is.
pub async fn switch(db: &Db, owner: &Owner, modality: &str, is_on: bool, at: Timestamp) -> Result<(), Error> {
    let row = row(owner, modality, at).set("is_on", is_on).or_update(KEY, &["is_on", "updated_at"]);
    db.execute(row).await.map(drop)
}

pub async fn all(db: &Db, owner: &Owner) -> Result<Vec<Modality>, Error> {
    let query = sql("select modality, platform_id, model_id, is_on from mcagents_modalities \
                     where account_type = ? and account_uuid = ? order by modality");
    db.fetch_all(query.bind(&owner.account_type).bind(&owner.account_uuid)).await
}
