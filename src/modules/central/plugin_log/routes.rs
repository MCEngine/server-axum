//! `/api/mclibs/log`. All of them take a JSON body.

use axum::extract::State;
use axum::routing::post;
use axum::{Extension, Json, Router};
use serde_json::{Value, json};

use super::{fields, repository, statistics};
use crate::error::Result;
use crate::http::JsonBody;
use crate::modules::central::keys::CentralCaller;
use crate::modules::central::servers;
use crate::state::AppState;

const MAX_PRUNED: i64 = 5000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/log/record", post(record))
        .route("/log/entries", post(entries))
        .route("/log/prune", post(prune))
        .route("/log/statistics", post(read_statistics))
}

async fn record(
    State(app): State<AppState>,
    Extension(caller): Extension<CentralCaller>,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let batch = fields::batch(&mut fields, app.now().millis());
    fields.finish()?;
    servers::require_own(&app.db, repository::SERVERS, &caller, &batch.server_id, app.now()).await?;
    repository::store(&app.db, &batch, app.now()).await?;
    Ok(Json(json!({ "recorded": batch.entries.len() })))
}

async fn entries(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let query = fields::query(&mut fields);
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "entries": repository::entries(&app.db, query).await? })))
}

/// The ready sums, which cost the same however much was recorded.
async fn read_statistics(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let query = fields::statistics(&mut fields);
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "rows": statistics::find(&app.db, query).await? })))
}

/// Deletes what is older than the caller keeps, a part at a time.
async fn prune(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let is_audit = fields.boolean("audit").required();
    let before = fields.int("before").min(0).required();
    let limit = fields.int("limit").min(1).max(MAX_PRUNED).required();
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "deleted": repository::prune(&app.db, is_audit, before, limit).await? })))
}
