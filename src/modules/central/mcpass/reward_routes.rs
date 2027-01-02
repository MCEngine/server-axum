//! The routes about the rewards of a pass, as `CentralPassRewards` of the plugin calls them.

use std::collections::BTreeMap;

use axum::extract::{FromRef, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{MAX_INT, PassKey};
use super::rewards::{self, RewardPlace, Season};
use super::service::PassService;
use crate::error::{Error, Result};
use crate::http::{JsonBody, Params};
use crate::modules::central::http::{AccountKey, int_param};
use crate::state::AppState;

const MAX_COST: usize = 2_000;
const MAX_TASK: usize = 128;
const MAX_TASKS: usize = 200;

const PASS: &str = "/accounts/{account_type}/{account_uuid}/passes/{pass_id}";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/definitions/{pass_id}/season", get(read_season).put(save_season))
        .route("/definitions/{pass_id}/costs", get(list_costs))
        .route("/definitions/{pass_id}/costs/{page}/{slot}", put(save_cost).delete(delete_cost))
        .route(&format!("{PASS}/rewards"), get(list_rewards))
        .route(&format!("{PASS}/rewards/{{page}}/{{slot}}"), post(claim).put(collect).delete(release))
        .route(&format!("{PASS}/points/take"), post(take_points))
        .route(&format!("{PASS}/progress"), get(progress).post(add_progress))
}

/// The route that deletes a pass, next to the ones that read and save it.
pub async fn delete_definition(State(app): State<AppState>, Params(id): Params<String>) -> Result<StatusCode> {
    if !rewards::delete_pass(&app.db, &id).await? {
        return Err(Error::not_found("pass_definition_not_found", "No such pass definition."));
    }
    Ok(StatusCode::NO_CONTENT)
}

fn place(page: &str, slot: &str) -> Result<RewardPlace> {
    Ok(RewardPlace { page: int_param("page", page)?, slot: int_param("slot", slot)? })
}

async fn read_season(State(app): State<AppState>, Params(id): Params<String>) -> Result<Json<Value>> {
    let season = rewards::find_season(&app.db, &id).await?;
    let season = season.ok_or_else(|| Error::not_found("pass_season_not_found", "This pass has no season."))?;
    Ok(Json(json!(season)))
}

async fn save_season(State(app): State<AppState>, Params(id): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let season = Season {
        starts_at: fields.whole_number("startsAt").nullable(),
        ends_at: fields.whole_number("endsAt").nullable(),
        cost: fields.text("cost").max(MAX_COST).required(),
    };
    fields.finish()?;
    PassService::from_ref(&app).definition(&id).await?;
    rewards::save_season(&app.db, &id, season).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_costs(State(app): State<AppState>, Params(id): Params<String>) -> Result<Json<Value>> {
    Ok(Json(json!(rewards::list_costs(&app.db, &id).await?)))
}

async fn save_cost(
    State(app): State<AppState>,
    Params((id, page, slot)): Params<(String, String, String)>,
    body: JsonBody,
) -> Result<StatusCode> {
    let place = place(&page, &slot)?;
    let mut fields = body.fields();
    let cost = fields.text("cost").max(MAX_COST).required();
    fields.finish()?;
    PassService::from_ref(&app).definition(&id).await?;
    rewards::save_cost(&app.db, &id, place, &cost).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_cost(
    State(app): State<AppState>,
    Params((id, page, slot)): Params<(String, String, String)>,
) -> Result<StatusCode> {
    rewards::delete_cost(&app.db, &id, place(&page, &slot)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_rewards(State(app): State<AppState>, pass: PassKey) -> Result<Json<Value>> {
    Ok(Json(json!(rewards::list_rewards(&app.db, &pass).await?)))
}

/// The place of a reward of one account in the path.
type OwnedPlace = (String, String, String, String, String);

fn owned((account_type, account_uuid, pass_id, page, slot): &OwnedPlace) -> Result<(PassKey, RewardPlace)> {
    let owner = AccountKey::from_path(account_type, account_uuid)?;
    Ok((PassKey { owner, pass_id: pass_id.clone() }, place(page, slot)?))
}

async fn claim(State(app): State<AppState>, Params(path): Params<OwnedPlace>) -> Result<Json<Value>> {
    let (pass, place) = owned(&path)?;
    PassService::from_ref(&app).find(&pass).await?;
    Ok(Json(json!({ "changed": rewards::claim(&app.db, &pass, place, app.now()).await? })))
}

async fn collect(State(app): State<AppState>, Params(path): Params<OwnedPlace>, body: JsonBody) -> Result<Json<Value>> {
    let (pass, place) = owned(&path)?;
    let mut fields = body.fields();
    let collected = fields.boolean("collected").required();
    fields.finish()?;
    Ok(Json(json!({ "changed": rewards::collect(&app.db, &pass, place, collected).await? })))
}

async fn release(State(app): State<AppState>, Params(path): Params<OwnedPlace>) -> Result<StatusCode> {
    let (pass, place) = owned(&path)?;
    rewards::release(&app.db, &pass, place).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn take_points(State(app): State<AppState>, pass: PassKey, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let points = fields.int("points").min(1).max(MAX_INT).required();
    fields.finish()?;
    Ok(Json(json!({ "changed": rewards::take_points(&app.db, &pass, points, app.now()).await? })))
}

async fn progress(State(app): State<AppState>, pass: PassKey) -> Result<Json<Value>> {
    Ok(Json(json!(rewards::progress(&app.db, &pass).await?)))
}

async fn add_progress(State(app): State<AppState>, pass: PassKey, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let amounts = fields.field("amounts").any().required();
    fields.finish()?;
    PassService::from_ref(&app).find(&pass).await?;
    rewards::add_progress(&app.db, &pass, &tasks(amounts)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reads `{"kill:zombie": 3}`: short names with amounts above 0.
fn tasks(amounts: Value) -> Result<BTreeMap<String, i64>> {
    let amounts: Option<BTreeMap<String, i64>> = serde_json::from_value(amounts).ok();
    let fits = |(task, amount): (&String, &i64)| !task.is_empty() && task.len() <= MAX_TASK && *amount > 0;
    amounts.filter(|amounts| amounts.len() <= MAX_TASKS && amounts.iter().all(fits)).ok_or_else(|| {
        Error::bad_request("invalid_progress", format!("Amounts above 0 of at most {MAX_TASKS} tasks are expected."))
    })
}
