//! `/api/mcagents/modalities`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};

use super::super::platforms::require_platform;
use super::super::{model_id, owner, platform_id};
use super::repository::{self, Modality};
use crate::error::Result;
use crate::http::{Fields, JsonBody, Query};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/modalities", get(all))
        .route("/modalities/model", post(select_model))
        .route("/modalities/switch", post(switch))
}

/// The plugin knows which kinds there are, so a new one needs no new server.
fn modality(fields: &mut Fields<'_>) -> String {
    fields.text("modality").trim().min(1).max(32).required()
}

async fn all(State(app): State<AppState>, query: Query) -> Result<Json<Vec<Modality>>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    fields.finish()?;
    Ok(Json(repository::all(&app.db, &owner).await?))
}

async fn select_model(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let modality = modality(&mut fields);
    let platform = platform_id(fields.query_int("platform_id"));
    let model = model_id(&mut fields);
    fields.finish()?;
    require_platform(&app.db, platform).await?;
    repository::select_model(&app.db, &owner, &modality, platform, &model, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn switch(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let owner = owner(&mut fields);
    let modality = modality(&mut fields);
    let is_on = fields.boolean("is_on").required();
    fields.finish()?;
    repository::switch(&app.db, &owner, &modality, is_on, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}
