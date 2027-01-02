//! `/definitions` and `/accounts/{type}/{uuid}/progress`.

use std::collections::HashSet;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, Definition, ProgressRecord};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query};
use crate::modules::central::http::AccountKey;
use crate::modules::central::universe::ensure_account;
use crate::state::AppState;
use crate::util::clock::Timestamp;

const MAX_ID: usize = 64;
const MAX_SCOPE: usize = 36;
const MAX_DEFINITION: usize = 65_000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/definitions", get(definitions))
        .route("/definitions/{id}", put(save_definition).delete(delete_definition))
        .route("/accounts/{account_type}/{account_uuid}/progress", get(read).put(merge))
        .route("/accounts/{account_type}/{account_uuid}/progress/{id}", delete(remove))
}

async fn definitions(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "definitions": repository::definitions(&app.db).await? })))
}

async fn save_definition(
    State(app): State<AppState>,
    Params(id): Params<String>,
    body: JsonBody,
) -> Result<StatusCode> {
    let mut fields = body.fields();
    let definition = fields.text("definition").min(2).max(MAX_DEFINITION).required();
    fields.finish()?;
    let row = Definition { id: known_id(id)?, definition };
    repository::save_definition(&app.db, row, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_definition(State(app): State<AppState>, Params(id): Params<String>) -> Result<StatusCode> {
    repository::delete_definition(&app.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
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
    let mut keys = HashSet::new();
    if records.iter().flatten().any(|record| !keys.insert((&record.achievement_id, &record.scope))) {
        fields.issue("progress", "An achievement is there twice in one scope.");
    }
    fields.finish()?;
    let records = records.into_iter().flatten().collect();

    let (tx, at) = (app.db.begin().await?, app.now());
    ensure_account(&tx, &owner, at).await?;
    repository::merge(&tx, &owner, records, at).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes the progress of one achievement in the scope `?scope=` back, the empty one by default.
async fn remove(
    State(app): State<AppState>,
    Params((account_type, account_uuid, id)): Params<(String, String, String)>,
    query: Query,
) -> Result<StatusCode> {
    let owner = AccountKey::from_path(&account_type, &account_uuid)?;
    let scope = query.text("scope").unwrap_or_default();
    repository::delete_progress(&app.db, &owner, &id, scope).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn known_id(id: String) -> Result<String> {
    let is_id = (1..=MAX_ID).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !is_id {
        return Err(Error::bad_request("invalid_id", "An id has 1 to 64 lower case letters, digits and underscores."));
    }
    Ok(id)
}

fn record(fields: &mut Fields<'_>) -> ProgressRecord {
    ProgressRecord {
        achievement_id: fields.text("achievementId").min(1).max(MAX_ID).required(),
        scope: fields.text("scope").max(MAX_SCOPE).required(),
        amount: fields.int("count").min(0).max(i32::MAX.into()).required(),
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
        "scope": record.scope,
        "count": record.amount,
        "unlockedAt": record.unlocked_at.map(Timestamp::millis),
    })
}
