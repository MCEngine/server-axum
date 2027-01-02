//! `/api/mcquest`, as `CentralQuestStore` of the plugin calls it.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, Progress};
use crate::error::{Error, Result};
use crate::http::{JsonBody, Params, Query, Validated};
use crate::modules::central::http::{uuid, uuid_param};
use crate::state::AppState;

const MAX_ID: usize = 64;
const MAX_DEFINITION: usize = 60_000;
const MAX_SCOPE: usize = 36;
const MAX_WORD: usize = 16;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/quests", get(quests))
        .route("/quests/{quest}", put(save_quest).delete(delete_quest))
        .route("/quests/{quest}/places", get(places).post(claim_place))
        .route("/players/{player}/progress", get(progress))
        .route("/players/{player}/progress/{quest}", put(save_progress))
}

fn quest_id(id: &str) -> Result<&str> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
    if id.is_empty() || id.len() > MAX_ID || !id.chars().all(allowed) {
        return Err(Error::bad_request("invalid_quest", "Not a quest id: a-z, 0-9, _ and -, at most 64."));
    }
    Ok(id)
}

fn word(field: Validated<'_, String>) -> String {
    field.min(1).max(MAX_WORD).required()
}

async fn quests(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "quests": repository::quests(&app.db).await? })))
}

async fn save_quest(State(app): State<AppState>, Params(quest): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let definition = fields.text("definition").min(2).max(MAX_DEFINITION).required();
    fields.strict();
    fields.finish()?;
    repository::save_quest(&app.db, quest_id(&quest)?, &definition).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_quest(State(app): State<AppState>, Params(quest): Params<String>) -> Result<StatusCode> {
    if !repository::delete_quest(&app.db, quest_id(&quest)?).await? {
        return Err(Error::not_found("quest_not_found", "No such quest."));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn progress(State(app): State<AppState>, Params(player): Params<String>) -> Result<Json<Value>> {
    let player = uuid_param("player", &player)?;
    Ok(Json(json!({ "rows": repository::progress(&app.db, &player).await? })))
}

async fn save_progress(
    State(app): State<AppState>,
    Params((player, quest)): Params<(String, String)>,
    body: JsonBody,
) -> Result<StatusCode> {
    let player = uuid_param("player", &player)?;
    let quest = quest_id(&quest)?.to_owned();
    let mut fields = body.fields();
    let scope = fields.text("scope").max(MAX_SCOPE).required();
    let period = word(fields.text("period"));
    let status = word(fields.text("status"));
    let progress = fields.int("count").min(0).required();
    let attempts = fields.int("attempts").min(0).required();
    let successes = fields.int("successes").min(0).required();
    let deadline = fields.int("deadline").min(0).required();
    fields.strict();
    fields.finish()?;
    let row = Progress { quest_id: quest, scope, period, status, progress, attempts, successes, deadline };
    repository::save_progress(&app.db, &player, row).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn claim_place(
    State(app): State<AppState>,
    Params(quest): Params<String>,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let scope = fields.text("scope").max(MAX_SCOPE).required();
    let player = uuid(fields.text("player")).required();
    let max = fields.int("max").min(1).required();
    fields.strict();
    fields.finish()?;
    let claimed = repository::claim_place(&app.db, quest_id(&quest)?, &scope, &player, max).await?;
    Ok(Json(json!({ "claimed": claimed })))
}

async fn places(State(app): State<AppState>, Params(quest): Params<String>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let scope = fields.text("scope").max(MAX_SCOPE).default(String::new());
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "taken": repository::places(&app.db, quest_id(&quest)?, &scope).await? })))
}
