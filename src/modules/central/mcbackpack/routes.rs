//! The routes under `/api/mcbackpack`. A write without a result answers 204.

use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{BackpackRecord, NewBackpack};
use super::service::BackpackService;
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query, Validated};
use crate::modules::central::http::{AccountKey, MAX_CONTENTS, account_type, uuid, uuid_param};
use crate::state::AppState;

/// Fits the 64 KB of a MySQL `text` in any script.
const MAX_TEXTURE: usize = 16_000;
const MAX_PASSWORD: usize = 1024;
/// The most backpacks in one answer. A caller that asks for more gets these.
const MAX_LISTED: i64 = 500;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/backpacks", post(create))
        .route("/backpacks/{backpack_uuid}", get(read).delete(remove))
        .route("/backpacks/{backpack_uuid}/owner", put(claim))
        .route("/backpacks/{backpack_uuid}/password", put(set_password).delete(remove_password))
        .route("/backpacks/{backpack_uuid}/password/verify", post(verify_password))
        .route("/backpacks/{backpack_uuid}/lock", post(lock).delete(unlock))
        .route("/backpacks/{backpack_uuid}/contents", put(set_contents))
        .route("/backpacks/{backpack_uuid}/texture", put(set_texture))
        .route("/accounts/{account_type}/{account_uuid}/backpacks", get(list))
}

/// The `{backpack_uuid}` of a path, in lower case.
struct BackpackId(String);

impl<S: Send + Sync> FromRequestParts<S> for BackpackId {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        let Params(id) = Params::<String>::from_request_parts(parts, state).await?;
        uuid_param("backpackUuid", &id).map(Self)
    }
}

fn texture(field: Validated<'_, String>) -> Validated<'_, String> {
    field.max(MAX_TEXTURE)
}

fn password(field: Validated<'_, String>) -> Validated<'_, String> {
    field.max(MAX_PASSWORD)
}

/// The owner a body names, or nobody when it names neither part of one.
fn optional_owner(fields: &mut Fields<'_>) -> Option<AccountKey> {
    let account_type = account_type(fields.text("accountType")).nullish();
    let account_uuid = uuid(fields.text("accountUuid")).nullish();
    if account_type.is_some() != account_uuid.is_some() {
        fields.issue("accountUuid", "An owner has a type and a UUID.");
    }
    Some(AccountKey { account_type: account_type?, account_uuid: account_uuid? })
}

async fn create(State(backpacks): State<BackpackService>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let new = NewBackpack {
        id: uuid(fields.text("uuid")).required(),
        texture: texture(fields.text("texture")).required(),
        size: fields.int("size").min(1).max(i32::MAX.into()).required(),
        owner: optional_owner(&mut fields),
    };
    fields.finish()?;
    backpacks.create(&new).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn read(State(backpacks): State<BackpackService>, BackpackId(id): BackpackId) -> Result<Json<Value>> {
    Ok(Json(view(&backpacks.find(&id).await?)))
}

/// Deletes a backpack for the server that holds its lock.
async fn remove(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<StatusCode> {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    fields.finish()?;
    backpacks.delete(&id, &server_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list(State(backpacks): State<BackpackService>, owner: AccountKey, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let limit = fields.query_int("limit").min(1).default(MAX_LISTED);
    fields.finish()?;
    let found: Value = backpacks.list(&owner, limit.min(MAX_LISTED)).await?.iter().map(view).collect();
    Ok(Json(json!({ "backpacks": found })))
}

async fn claim(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let owner = AccountKey {
        account_type: account_type(fields.text("accountType")).required(),
        account_uuid: uuid(fields.text("accountUuid")).required(),
    };
    fields.finish()?;
    Ok(Json(json!({ "claimed": backpacks.claim(&id, &owner).await? })))
}

async fn set_password(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<StatusCode> {
    let mut fields = body.fields();
    let password = password(fields.text("rawPassword")).required();
    fields.finish()?;
    backpacks.set_password(&id, &password).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn verify_password(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let password = password(fields.text("rawPassword")).required();
    fields.finish()?;
    Ok(Json(json!({ "valid": backpacks.check_password(&id, &password).await? })))
}

/// Takes the password, or `force` to remove it without one.
async fn remove_password(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let is_forced = fields.boolean("force").default(false);
    let password = password(fields.text("rawPassword"));
    let password = if is_forced { None } else { Some(password.required()) };
    fields.finish()?;
    let is_gone = match password {
        Some(password) => backpacks.remove_password(&id, &password).await?,
        None => {
            backpacks.force_password_off(&id).await?;
            true
        }
    };
    Ok(Json(json!({ "success": is_gone })))
}

/// Takes the lock of a backpack, or with `renew` only refreshes it.
async fn lock(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    let stale_seconds = fields.int("stale_seconds").min(1).max(3600).default(30);
    let is_renewal = fields.boolean("renew").default(false);
    fields.finish()?;
    let backpack = if is_renewal {
        backpacks.renew_lock(&id, &server_id).await?
    } else {
        backpacks.lock(&id, &server_id, stale_seconds).await?
    };
    Ok(Json(json!({ "backpack": view(&backpack) })))
}

async fn unlock(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<StatusCode> {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    fields.finish()?;
    backpacks.unlock(&id, &server_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_contents(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<StatusCode> {
    let mut fields = body.fields();
    let contents = fields.text("contents").max(MAX_CONTENTS).nullable();
    let server_id = uuid(fields.text("server_id")).required();
    let is_released = fields.boolean("release").default(false);
    fields.finish()?;
    backpacks.set_contents(&id, contents.as_deref(), &server_id, is_released).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_texture(
    State(backpacks): State<BackpackService>,
    BackpackId(id): BackpackId,
    body: JsonBody,
) -> Result<StatusCode> {
    let mut fields = body.fields();
    let texture = texture(fields.text("texture")).required();
    fields.finish()?;
    backpacks.set_texture(&id, &texture).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn view(backpack: &BackpackRecord) -> Value {
    json!({
        "uuid": backpack.id,
        "textureValue": backpack.texture,
        "hasPassword": backpack.password_hash.is_some(),
        "size": backpack.size,
        "contents": backpack.contents,
        "accountType": backpack.account_type,
        "accountUuid": backpack.account_uuid,
    })
}
