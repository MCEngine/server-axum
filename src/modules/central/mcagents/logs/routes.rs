//! `/api/mcagents/logs`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};

use super::super::{model_id, owner, platform_id};
use super::repository::{self, Log, NewLog};
use crate::error::Result;
use crate::http::{JsonBody, Query};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/logs", get(newest).post(add))
}

async fn add(State(app): State<AppState>, body: JsonBody) -> Result<(StatusCode, Json<Log>)> {
    let mut fields = body.fields();
    let new = NewLog {
        owner: owner(&mut fields),
        platform_id: platform_id(fields.query_int("platform_id")),
        model_id: model_id(&mut fields),
        chat_history: fields.text("chat_history").required(),
        token_total_usage: fields.int("token_total_usage").min(0).required(),
    };
    fields.finish()?;
    Ok((StatusCode::CREATED, Json(repository::add(&app.db, new, app.now()).await?)))
}

async fn newest(State(app): State<AppState>, query: Query) -> Result<Json<Vec<Log>>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    let limit = fields.query_int("limit").min(1).max(500).default(20);
    fields.finish()?;
    Ok(Json(repository::newest(&app.db, &owner, limit).await?))
}
