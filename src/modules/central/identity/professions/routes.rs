//! `/v1/professions`, `/v1/profession-logs` and the professions of a player.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::super::{code, code_param};
use super::repository::{self, Profession, Progress};
use crate::error::{Error, Result};
use crate::http::{JsonBody, Params};
use crate::modules::central::http::{uuid, uuid_param};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/professions", get(list).post(add))
        .route("/profession-logs", post(log))
        .route("/players/{uuid}/profession", get(worn).put(wear))
        .route("/players/{uuid}/professions/{code}/progress", get(progress).put(save_progress))
}

async fn add(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let profession = Profession {
        system_code: code(fields.text("systemCode")).required(),
        display_name: fields.text("displayName").min(1).max(255).required(),
    };
    fields.finish()?;
    repository::add(&app.db, profession, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list(State(app): State<AppState>) -> Result<Json<Value>> {
    let view = |row: Profession| json!({ "systemCode": row.system_code, "displayName": row.display_name });
    Ok(Json(repository::list(&app.db).await?.into_iter().map(view).collect()))
}

async fn worn(State(app): State<AppState>, Params(uuid): Params<String>) -> Result<Json<Value>> {
    let code = repository::worn(&app.db, &uuid_param("uuid", &uuid)?)
        .await?
        .ok_or_else(|| Error::not_found("profession_not_worn", "The player wears no profession."))?;
    Ok(Json(json!({ "professionCode": code })))
}

async fn wear(State(app): State<AppState>, Params(uuid): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let player = uuid_param("uuid", &uuid)?;
    let mut fields = body.fields();
    let code = code(fields.text("professionCode")).required();
    fields.finish()?;
    if !repository::exists(&app.db, &code).await? {
        return Err(Error::unprocessable("unknown_profession", format!("No profession {code} is registered.")));
    }
    repository::wear(&app.db, &player, &code, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn progress(
    State(app): State<AppState>,
    Params((uuid, code)): Params<(String, String)>,
) -> Result<Json<Progress>> {
    let progress = repository::progress(&app.db, &uuid_param("uuid", &uuid)?, &code_param(&code)?).await?;
    let missing = || Error::not_found("progress_not_found", "The player never wore this profession.");
    Ok(Json(progress.ok_or_else(missing)?))
}

async fn save_progress(
    State(app): State<AppState>,
    Params((uuid, code)): Params<(String, String)>,
    body: JsonBody,
) -> Result<StatusCode> {
    let (player, code) = (uuid_param("uuid", &uuid)?, code_param(&code)?);
    let mut fields = body.fields();
    let progress = Progress { level: fields.int("level").required(), exp: fields.int("exp").required() };
    fields.finish()?;
    repository::save_progress(&app.db, &player, &code, progress, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn log(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let player = uuid(fields.text("playerUuid")).required();
    let code = code(fields.text("professionCode")).required();
    let action = fields.text("actionType").min(1).max(50).required();
    fields.finish()?;
    repository::log(&app.db, &player, &code, &action, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}
