//! `/v1/professions`, `/v1/profession-wears` and the professions of a player.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::super::{code, code_param};
use super::repository::{self, Profession, Progress, Wear};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query};
use crate::modules::central::http::{uuid, uuid_param};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/professions", get(list).post(add))
        .route("/professions/{code}/drop-on-death", get(drop_on_death).put(set_drop_on_death))
        .route("/profession-wears", get(wears).post(record))
        .route("/profession-wears/time", post(add_time))
        .route("/profession-wears/totals", get(totals))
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

fn unknown_profession() -> Error {
    Error::not_found("profession_not_found", "No such profession is registered.")
}

async fn drop_on_death(State(app): State<AppState>, Params(code): Params<String>) -> Result<Json<Value>> {
    let value = repository::drop_on_death(&app.db, &code_param(&code)?).await?.ok_or_else(unknown_profession)?;
    Ok(Json(json!({ "dropOnDeath": value })))
}

async fn set_drop_on_death(
    State(app): State<AppState>,
    Params(code): Params<String>,
    body: JsonBody,
) -> Result<StatusCode> {
    let code = code_param(&code)?;
    let mut fields = body.fields();
    let value = fields.boolean("dropOnDeath").required();
    fields.finish()?;
    // Asked first, because MySQL counts no row when the value stays the same.
    if !repository::exists(&app.db, &code).await? {
        return Err(unknown_profession());
    }
    repository::set_drop_on_death(&app.db, &code, value).await?;
    Ok(StatusCode::NO_CONTENT)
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

fn read_progress(fields: &mut Fields<'_>) -> Progress {
    Progress { level: fields.int("level").required(), exp: fields.int("exp").required() }
}

/// Writes the progress. With `expected` only over that one, so a server that knows an old
/// progress overwrites nothing.
async fn save_progress(
    State(app): State<AppState>,
    Params((uuid, code)): Params<(String, String)>,
    body: JsonBody,
) -> Result<StatusCode> {
    let (player, code) = (uuid_param("uuid", &uuid)?, code_param(&code)?);
    let mut fields = body.fields();
    let new = read_progress(&mut fields);
    let expected = fields.field("expected").object(read_progress).nullish();
    fields.finish()?;
    let Some(expected) = expected else {
        repository::save_progress(&app.db, &player, &code, new, app.now()).await?;
        return Ok(StatusCode::NO_CONTENT);
    };
    if !repository::replace_progress(&app.db, &player, &code, &expected, new, app.now()).await? {
        return Err(Error::conflict("progress_changed", "The stored progress is not the expected one."));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn record(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let player = uuid(fields.text("playerUuid")).required();
    let code = code(fields.text("professionCode")).nullish();
    let cause = fields.text("cause").min(1).max(16).required();
    fields.finish()?;
    let changed = repository::record(&app.db, &player, code.as_deref(), &cause, app.now()).await?;
    Ok(Json(json!({ "changed": changed })))
}

async fn add_time(State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let player = uuid(fields.text("playerUuid")).required();
    let seconds = fields.int("seconds").min(1).required();
    fields.finish()?;
    repository::add_time(&app.db, &player, seconds).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn totals(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let player = query.text("player").map(|uuid| uuid_param("player", uuid)).transpose()?;
    Ok(Json(json!(repository::totals(&app.db, player.as_deref()).await?)))
}

async fn wears(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let code = code_param(query.text("profession").unwrap_or_default())?;
    let mut fields = query.fields();
    let limit = fields.query_int("limit").min(1).max(100).default(10);
    fields.finish()?;
    let view = |wear: Wear| {
        json!({
            "playerUuid": wear.player_uuid, "professionCode": wear.profession_code,
            "wornAt": wear.worn_at, "wornCause": wear.worn_cause,
            "removedAt": wear.removed_at, "removedCause": wear.removed_cause,
            "replacedBy": wear.replaced_by, "playedSeconds": wear.played_seconds,
        })
    };
    Ok(Json(repository::newest(&app.db, &code, limit).await?.into_iter().map(view).collect()))
}
