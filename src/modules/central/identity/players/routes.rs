//! `/v1/players` and the stats of a player.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, STATS, Stats};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params};
use crate::modules::central::http::{uuid, uuid_param};
use crate::state::AppState;

/// The most one request adds to a stat or takes from it.
const MAX_CHANGE: i64 = 1_000_000_000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/players", post(create))
        .route("/players/{uuid}/stats", get(read).put(save))
        .route("/players/{uuid}/stats/change", post(change))
        .route("/players/{uuid}/stats/{key}", get(read_one))
        .route("/players/{uuid}/stats/{key}/add", post(add))
}

fn unknown_player() -> Error {
    Error::not_found("player_not_found", "No such player.")
}

fn stat_param(name: &str) -> Result<&'static str> {
    let known = STATS.into_iter().find(|stat| *stat == name);
    known.ok_or_else(|| Error::bad_request("unknown_stat", format!("No stat named {name}.")))
}

fn stats(fields: &mut Fields<'_>) -> Stats {
    let mut stat = |name| fields.int(name).required();
    Stats {
        stat_points: stat("statPoints"),
        energy: stat("energy"),
        health: stat("health"),
        food: stat("food"),
        strength: stat("strength"),
        defense: stat("defense"),
        wisdom: stat("wisdom"),
        luck: stat("luck"),
        agility: stat("agility"),
        resilience: stat("resilience"),
    }
}

/// Creates only when absent: the plugin calls it on every join.
async fn create(State(app): State<AppState>, body: JsonBody) -> Result<Response> {
    let mut fields = body.fields();
    let player = uuid(fields.text("playerUuid")).required();
    let stats = fields.field("stats").object(stats).required();
    fields.finish()?;
    let created = repository::create(&app.db, &player, &stats, app.now()).await?;
    let status = if created { StatusCode::CREATED } else { StatusCode::OK };
    Ok((status, Json(json!({ "playerUuid": player }))).into_response())
}

async fn read(State(app): State<AppState>, Params(uuid): Params<String>) -> Result<Json<Stats>> {
    let stats = repository::stats(&app.db, &uuid_param("uuid", &uuid)?).await?;
    Ok(Json(stats.ok_or_else(unknown_player)?))
}

async fn save(State(app): State<AppState>, Params(uuid): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let stats = stats(&mut fields);
    fields.finish()?;
    found(repository::save(&app.db, &uuid_param("uuid", &uuid)?, &stats, app.now()).await?)
}

async fn read_one(State(app): State<AppState>, Params((uuid, key)): Params<(String, String)>) -> Result<Json<Value>> {
    let stat = stat_param(&key)?;
    let value = repository::stat(&app.db, &uuid_param("uuid", &uuid)?, stat).await?;
    Ok(Json(json!({ "value": value.ok_or_else(unknown_player)? })))
}

async fn add(
    State(app): State<AppState>,
    Params((uuid, key)): Params<(String, String)>,
    body: JsonBody,
) -> Result<StatusCode> {
    let stat = stat_param(&key)?;
    let mut fields = body.fields();
    let amount = fields.int("amount").required();
    fields.finish()?;
    found(repository::add(&app.db, &uuid_param("uuid", &uuid)?, stat, amount, app.now()).await?)
}

/// Adds to several stats at once, such as points that become strength.
async fn change(State(app): State<AppState>, Params(uuid): Params<String>, body: JsonBody) -> Result<Json<Stats>> {
    let player = uuid_param("uuid", &uuid)?;
    let mut fields = body.fields();
    let changes = fields.field("changes").map(|slot| slot.int().min(-MAX_CHANGE).max(MAX_CHANGE).required()).required();
    fields.finish()?;
    let column = |name: &str| if name == "statPoints" { Ok("stat_points") } else { stat_param(name) };
    let changes = changes.into_iter().map(|(name, amount)| Ok((column(&name)?, amount))).collect::<Result<Vec<_>>>()?;

    let tx = app.db.begin().await?;
    let is_changed = repository::change(&tx, &player, &changes, app.now()).await?;
    let stats = repository::stats(&tx, &player).await?.ok_or_else(unknown_player)?;
    if !is_changed {
        return Err(Error::conflict("not_enough", "A stat would fall below zero, so nothing changed."));
    }
    tx.commit().await?;
    Ok(Json(stats))
}

/// The answer of a change to a player who may not exist.
fn found(found: bool) -> Result<StatusCode> {
    if found { Ok(StatusCode::NO_CONTENT) } else { Err(unknown_player()) }
}
