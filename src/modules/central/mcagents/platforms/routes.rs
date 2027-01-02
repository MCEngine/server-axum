//! `/api/mcagents/platforms` and `/api/mcagents/models`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use super::super::{model_id, platform_id};
use super::repository::{self, Model, Platform, require_platform};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/platforms", get(platforms).post(add_platform))
        .route("/platforms/{id}", get(platform))
        .route("/models", get(models).post(add_model).delete(remove_model))
        .route("/models/find", get(find_model))
}

async fn add_platform(State(app): State<AppState>, body: JsonBody) -> Result<Json<Platform>> {
    let mut fields = body.fields();
    let name = fields.text("display_name").trim().min(1).max(64).required();
    let url = fields.text("url").url().max(2048).required();
    fields.finish()?;
    Ok(Json(repository::ensure_platform(&app.db, &name, &url, app.now()).await?))
}

async fn platforms(State(app): State<AppState>) -> Result<Json<Vec<Platform>>> {
    Ok(Json(repository::platforms(&app.db).await?))
}

async fn platform(State(app): State<AppState>, Params(id): Params<String>) -> Result<Json<Platform>> {
    // The number fails like a field without a name.
    let id = json!({ "": id });
    let mut fields = Fields::new(Some(&id));
    let id = platform_id(fields.query_int(""));
    fields.finish()?;
    let platform = repository::platform(&app.db, id).await?;
    Ok(Json(platform.ok_or_else(|| Error::not_found("platform_not_found", "No such platform."))?))
}

async fn add_model(State(app): State<AppState>, body: JsonBody) -> Result<Json<Model>> {
    let mut fields = body.fields();
    let platform = platform_id(fields.query_int("platform_id"));
    let model = model_id(&mut fields);
    fields.finish()?;
    require_platform(&app.db, platform).await?;
    Ok(Json(repository::ensure_model(&app.db, platform, &model, app.now()).await?))
}

async fn models(State(app): State<AppState>, query: Query) -> Result<Json<Vec<Model>>> {
    let mut fields = query.fields();
    let platform = platform_id(fields.query_int("platform_id"));
    fields.finish()?;
    Ok(Json(repository::models(&app.db, platform).await?))
}

/// Removes a model and every choice of it. One that saved conversations name stays.
async fn remove_model(State(app): State<AppState>, query: Query) -> Result<StatusCode> {
    let mut fields = query.fields();
    let platform = platform_id(fields.query_int("platform_id"));
    let model = model_id(&mut fields);
    fields.finish()?;
    if repository::remove_model(&app.db, platform, &model).await? {
        return Ok(StatusCode::NO_CONTENT);
    }
    if repository::model(&app.db, platform, &model).await?.is_none() {
        return Err(Error::not_found("model_not_found", "No such model."));
    }
    Err(Error::conflict("model_in_use", "Saved conversations name this model."))
}

async fn find_model(State(app): State<AppState>, query: Query) -> Result<Json<Model>> {
    let mut fields = query.fields();
    let platform = platform_id(fields.query_int("platform_id"));
    let model = model_id(&mut fields);
    fields.finish()?;
    let model = repository::model(&app.db, platform, &model).await?;
    Ok(Json(model.ok_or_else(|| Error::not_found("model_not_found", "No such model."))?))
}
