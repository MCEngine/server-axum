//! The routes under `/api/mcpass`. A write answers 204.

use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{DefinitionRecord, LevelPrice, MAX_INT, PassKey, PassRecord};
use super::reward_routes;
use super::service::PassService;
use crate::error::{Error, Result};
use crate::http::{JsonBody, Params, Validated};
use crate::modules::central::http::{AccountKey, int_param};
use crate::state::AppState;
use crate::util::js;

/// What `varchar(255)` holds.
const MAX_ID: usize = 255;
/// Fits the 64 KB of a MySQL `text` in any script.
const MAX_TEXTURE: usize = 16_000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/accounts/{account_type}/{account_uuid}/passes", get(list).post(grant))
        .route(
            "/accounts/{account_type}/{account_uuid}/passes/active",
            get(read_active).put(activate).delete(deactivate),
        )
        .route("/accounts/{account_type}/{account_uuid}/passes/{pass_id}", get(read))
        .route("/accounts/{account_type}/{account_uuid}/passes/{pass_id}/points", post(add_points).put(set_points))
        .route("/accounts/{account_type}/{account_uuid}/passes/{pass_id}/time-end", put(set_end))
        .route("/accounts/{account_type}/{account_uuid}/passes/{pass_id}/level", post(move_level))
        .route("/definitions", get(list_definitions))
        .route(
            "/definitions/{pass_id}",
            get(read_definition).put(save_definition).delete(reward_routes::delete_definition),
        )
        .route("/definitions/{pass_id}/currency", put(set_price))
        .route("/definitions/{pass_id}/name", put(rename))
        .route("/definitions/{pass_id}/items/pages", get(count_pages))
        .route("/definitions/{pass_id}/items/{page}", get(read_items).put(save_items))
        .merge(reward_routes::routes())
}

impl<S: Send + Sync> FromRequestParts<S> for PassKey {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        let Params((account_type, account_uuid, pass_id)) =
            Params::<(String, String, String)>::from_request_parts(parts, state).await?;
        Ok(Self { owner: AccountKey::from_path(&account_type, &account_uuid)?, pass_id })
    }
}

fn pass_id(field: Validated<'_, String>) -> Validated<'_, String> {
    field.min(1).max(MAX_ID)
}

fn named_pass(owner: AccountKey, body: &JsonBody) -> Result<PassKey> {
    let mut fields = body.fields();
    let pass_id = pass_id(fields.text("mcpassId")).required();
    fields.finish()?;
    Ok(PassKey { owner, pass_id })
}

fn count(field: Validated<'_, i64>) -> Validated<'_, i64> {
    field.min(0).max(MAX_INT)
}

async fn list(State(passes): State<PassService>, owner: AccountKey) -> Result<Json<Value>> {
    Ok(Json(passes.list(&owner).await?.iter().map(pass_view).collect()))
}

async fn grant(State(passes): State<PassService>, owner: AccountKey, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    // `passes/active` is the active pass, so one of that name could never be read.
    let pass_id = pass_id(fields.text("mcpassId")).check(|id| id != "active", "Reserved.").required();
    fields.finish()?;
    passes.grant(&PassKey { owner, pass_id }).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn read(State(passes): State<PassService>, pass: PassKey) -> Result<Json<Value>> {
    Ok(Json(pass_view(&passes.find(&pass).await?)))
}

async fn read_active(State(passes): State<PassService>, owner: AccountKey) -> Result<Json<Value>> {
    Ok(Json(pass_view(&passes.active(&owner).await?)))
}

async fn activate(State(passes): State<PassService>, owner: AccountKey, body: JsonBody) -> Result<StatusCode> {
    passes.activate(&named_pass(owner, &body)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn deactivate(State(passes): State<PassService>, owner: AccountKey) -> Result<StatusCode> {
    passes.deactivate(&owner).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_points(State(passes): State<PassService>, pass: PassKey, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let amount = fields.int("amount").min(i32::MIN.into()).max(MAX_INT).required();
    fields.finish()?;
    passes.add_points(&pass, amount).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_points(State(passes): State<PassService>, pass: PassKey, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let points = count(fields.int("points")).required();
    fields.finish()?;
    passes.set_points(&pass, points).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_end(State(passes): State<PassService>, pass: PassKey, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let ends_at = fields.text("timeEnd").datetime().nullable();
    fields.finish()?;
    passes.set_end(&pass, ends_at).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn move_level(State(passes): State<PassService>, pass: PassKey, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let expected = fields.int("expected").required();
    let level = count(fields.int("level")).required();
    fields.finish()?;
    passes.move_level(&pass, expected, level).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_definitions(State(passes): State<PassService>) -> Result<Json<Value>> {
    Ok(Json(passes.definitions().await?.iter().map(definition_view).collect()))
}

async fn read_definition(State(passes): State<PassService>, Params(id): Params<String>) -> Result<Json<Value>> {
    Ok(Json(definition_view(&passes.definition(&id).await?)))
}

async fn save_definition(
    State(passes): State<PassService>,
    Params(id): Params<String>,
    body: JsonBody,
) -> Result<StatusCode> {
    if js::length(&id) > MAX_ID {
        return Err(Error::bad_request("invalid_pass_id", format!("A pass id has at most {MAX_ID} characters.")));
    }
    let mut fields = body.fields();
    let head_texture = fields.text("headTexture").max(MAX_TEXTURE).required();
    fields.finish()?;
    passes.save_definition(&id, &head_texture).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_price(
    State(passes): State<PassService>,
    Params(id): Params<String>,
    body: JsonBody,
) -> Result<StatusCode> {
    let mut fields = body.fields();
    let price = LevelPrice {
        currency: fields.text("currency").max(64).required(),
        level_cost: fields.whole_number("levelCost").min(0).required(),
        max_level: count(fields.int("maxLevel")).required(),
    };
    fields.finish()?;
    passes.set_price(&id, price).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn rename(State(passes): State<PassService>, Params(id): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let name = fields.text("name").min(1).max(64).required();
    fields.finish()?;
    passes.rename(&id, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn count_pages(State(passes): State<PassService>, Params(id): Params<String>) -> Result<Json<Value>> {
    Ok(Json(json!({ "pages": passes.last_page(&id).await? })))
}

async fn read_items(
    State(passes): State<PassService>,
    Params((id, page)): Params<(String, String)>,
) -> Result<Json<Value>> {
    let page = int_param("page", &page)?;
    Ok(Json(json!({ "contents": passes.items(&id, page).await? })))
}

async fn save_items(
    State(passes): State<PassService>,
    Params((id, page)): Params<(String, String)>,
    body: JsonBody,
) -> Result<StatusCode> {
    let page = int_param("page", &page)?;
    let mut fields = body.fields();
    let contents = fields.text("contents").required();
    fields.finish()?;
    passes.save_items(&id, page, &contents).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn pass_view(pass: &PassRecord) -> Value {
    json!({
        "id": pass.id,
        "accountType": pass.account_type,
        "accountUuid": pass.account_uuid,
        "mcpassId": pass.mcpass_id,
        "active": pass.is_active,
        "points": pass.points,
        "timeEnd": pass.ends_at,
        "level": pass.level,
    })
}

fn definition_view(definition: &DefinitionRecord) -> Value {
    json!({
        "id": definition.id,
        "headTexture": definition.head_texture,
        "currency": definition.currency,
        "levelCost": definition.level_cost,
        "maxLevel": definition.max_level,
        "name": definition.name,
    })
}
