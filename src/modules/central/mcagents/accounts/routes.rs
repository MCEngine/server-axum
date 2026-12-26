//! `/api/mcagents/accounts`, `/api/mcagents/sessions`, `/api/mcagents/modes` and `/api/mcagents/limits`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};

use super::super::platforms::require_platform;
use super::super::{model_id, owner, platform_id};
use super::repository::{self, Account, Limit, Mode, Session};
use crate::error::{Error, Result};
use crate::http::{JsonBody, Query};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/accounts", get(account).post(save_account).delete(delete_accounts))
        .route("/sessions", get(session).post(select_model))
        .route("/modes", get(mode).post(select_mode))
        .route("/limits", get(limits).post(save_limit))
}

fn no_key() -> Error {
    Error::not_found("account_not_found", "No key is stored for this account.")
}

async fn save_account(State(app): State<AppState>, body: JsonBody) -> Result<Json<Account>> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let platform = platform_id(fields.query_int("platform_id"));
    let token = fields.text("token").min(1).max(8192).required();
    fields.finish()?;
    require_platform(&app.db, platform).await?;
    repository::save_account(&app.db, &owner, platform, &token, app.now()).await?;
    Ok(Json(repository::account(&app.db, &owner, platform).await?.ok_or_else(no_key)?))
}

async fn account(State(app): State<AppState>, query: Query) -> Result<Json<Account>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    let platform = platform_id(fields.query_int("platform_id"));
    fields.finish()?;
    Ok(Json(repository::account(&app.db, &owner, platform).await?.ok_or_else(no_key)?))
}

async fn delete_accounts(State(app): State<AppState>, query: Query) -> Result<StatusCode> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    let platform = fields.query_int("platform_id").positive().optional();
    fields.finish()?;
    repository::delete_accounts(&app.db, &owner, platform).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn select_model(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let platform = platform_id(fields.query_int("platform_id"));
    let model = model_id(&mut fields);
    fields.finish()?;
    require_platform(&app.db, platform).await?;
    repository::select_model(&app.db, &owner, platform, &model, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn session(State(app): State<AppState>, query: Query) -> Result<Json<Session>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    fields.finish()?;
    let session = repository::session(&app.db, &owner).await?;
    Ok(Json(session.ok_or_else(|| Error::not_found("session_not_found", "No model is selected for this account."))?))
}

async fn select_mode(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let mode = fields.choice("agent_mode", &["agentic", "filter", "manual"]).required();
    fields.finish()?;
    repository::select_mode(&app.db, &owner, mode, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn mode(State(app): State<AppState>, query: Query) -> Result<Json<Mode>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    fields.finish()?;
    let mode = repository::mode(&app.db, &owner).await?;
    Ok(Json(mode.ok_or_else(|| Error::not_found("mode_not_found", "This account chose no mode."))?))
}

async fn save_limit(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let name = fields.choice("limit_name", &["slaves", "iterations"]).required();
    let amount = fields.int("amount").min(0).max(i64::from(i32::MAX)).required();
    fields.finish()?;
    repository::save_limit(&app.db, &owner, name, amount, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The limits an account chose; the plugin knows the default of the others.
async fn limits(State(app): State<AppState>, query: Query) -> Result<Json<Vec<Limit>>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    fields.finish()?;
    Ok(Json(repository::limits(&app.db, &owner).await?))
}
