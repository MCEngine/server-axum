//! `GET` and `PUT /accounts/{type}/{uuid}/progress`.

use std::collections::HashSet;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, ProgressRecord};
use crate::error::Result;
use crate::http::{Fields, JsonBody};
use crate::modules::central::http::AccountKey;
use crate::modules::central::universe::ensure_account;
use crate::state::AppState;
use crate::util::clock::Timestamp;

pub fn routes() -> Router<AppState> {
    Router::new().route("/accounts/{account_type}/{account_uuid}/progress", get(read).put(merge))
}

async fn read(State(app): State<AppState>, owner: AccountKey) -> Result<Json<Value>> {
    let progress: Value = repository::list(&app.db, &owner).await?.iter().map(view).collect();
    Ok(Json(json!({ "progress": progress })))
}

/// Merges what a server sends into what is stored, so it may send only what changed.
async fn merge(State(app): State<AppState>, owner: AccountKey, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let list = fields.field("progress").list();
    let records = list.each(|item| item.object(record).map(None, Some).required()).required();
    let mut ids = HashSet::new();
    if records.iter().flatten().any(|record| !ids.insert(&record.achievement_id)) {
        fields.issue("progress", "An achievement is there twice.");
    }
    fields.finish()?;
    let records = records.into_iter().flatten().collect();

    let (tx, at) = (app.db.begin().await?, app.now());
    ensure_account(&tx, &owner, at).await?;
    repository::merge(&tx, &owner, records, at).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn record(fields: &mut Fields<'_>) -> ProgressRecord {
    ProgressRecord {
        achievement_id: fields.text("achievementId").min(1).max(128).required(),
        tier: fields.int("tier").min(0).max(i32::MAX.into()).required(),
        unlocked_at: fields
            .int("unlockedAt")
            .min(0)
            .try_map(Timestamp::EPOCH, "Out of range.", Timestamp::from_millis)
            .nullish(),
    }
}

fn view(record: &ProgressRecord) -> Value {
    json!({
        "achievementId": record.achievement_id,
        "tier": record.tier,
        "unlockedAt": record.unlocked_at.map(Timestamp::millis),
    })
}
