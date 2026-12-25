//! `/api/mclog/logs`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, LogEntry};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query};
use crate::modules::central::http::int_param;
use crate::state::AppState;
use crate::util::clock::Timestamp;
use crate::util::js::json_number;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/logs", get(newest).post(add))
        .route("/logs/count", get(count))
        .route("/logs/search", post(search))
        .route("/logs/prune", post(prune))
        .route("/logs/{id}/embeddings", put(embed))
}

fn model_name(fields: &mut Fields<'_>) -> String {
    fields.text("model_name").trim().lower().min(1).max(255).required()
}

fn embedding(fields: &mut Fields<'_>) -> Vec<f64> {
    fields.field("embedding").list().min(1).max(8192).each(|item| item.number().required()).required()
}

async fn add(State(app): State<AppState>, body: JsonBody) -> Result<(StatusCode, Json<LogEntry>)> {
    let mut fields = body.fields();
    let contents = fields.text("contents").min(1).max(100_000).required();
    fields.finish()?;
    Ok((StatusCode::CREATED, Json(repository::add(&app.db, contents, app.now()).await?)))
}

async fn newest(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let limit = fields.query_int("limit").min(1).max(500).default(20);
    fields.finish()?;
    Ok(Json(json!({ "logs": repository::newest(&app.db, limit).await? })))
}

async fn count(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "count": repository::count(&app.db).await? })))
}

async fn embed(State(app): State<AppState>, Params(id): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let (model, embedding) = (model_name(&mut fields), embedding(&mut fields));
    fields.finish()?;
    let id = int_param("id", &id)?;
    if !repository::exists(&app.db, id).await? {
        return Err(Error::not_found("log_not_found", "No such log."));
    }
    repository::save_embedding(&app.db, id, &model, &embedding).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes what is older than the caller keeps.
async fn prune(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let before = fields.int("before").min(0);
    let before = before.try_map(Timestamp::EPOCH, "Out of range.", Timestamp::from_millis).required();
    fields.finish()?;
    Ok(Json(json!({ "deleted": repository::prune(&app.db, before).await? })))
}

async fn search(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let (model, embedding) = (model_name(&mut fields), embedding(&mut fields));
    let limit = fields.int("limit").min(1).max(100).default(10);
    fields.finish()?;
    let found = repository::search(&app.db, &model, &embedding, limit as usize).await?;
    let view = |(entry, similarity): (LogEntry, f64)| {
        json!({
            "id": entry.id,
            "contents": entry.contents,
            "created_at": entry.created_at,
            "similarity": json_number(similarity),
        })
    };
    Ok(Json(json!({ "matches": found.into_iter().map(view).collect::<Vec<_>>() })))
}
