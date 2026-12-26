//! The routes of accounts, session locks, worlds and chests, which `/api/mcmultiverse` and
//! `/api/mcrealm` both have.
//!
//! Where a body and a path are both wrong, the answer names the one that is read first
//! here, as it always did.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::access_routes::{AccessPlace, Place, access_routes};
use super::accounts::{self, Limits, MAX_PERSONAL_WORLDS};
use super::chests::{self, Block};
use super::contents::contents;
use super::path::PathNames;
use super::world_guard::{WorldGuard, WorldWriter};
use super::worlds::{self, NewWorld};
use super::{membership_routes, name_routes, sessions};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody};
use crate::modules::central::access::RuleTable;
use crate::modules::central::http::{AccountKey, account_type, uuid};
use crate::state::AppState;

/// Tells which names of worlds a plugin has. The name is the folder of the world.
type NameRule = fn(&str) -> bool;

const MAX_WORLD_NAME: usize = 255;

pub fn routes(is_world_name: NameRule, guard: WorldGuard) -> Router<AppState> {
    let set_status =
        |status: &'static str| post(move |app: State<AppState>, path: PathNames| set_world_status(app, path, status));
    Router::new()
        .route("/accounts/{accountType}/{accountUuid}", get(read_account).put(save_account))
        .route("/accounts/{accountType}/{accountUuid}/property", patch(set_limits))
        .route("/accounts/{accountType}/{accountUuid}/personal-worlds", post(add_personal_worlds))
        .route("/accounts/{accountType}/{accountUuid}/session", post(acquire_session).delete(release_session))
        .route("/worlds", get(list_worlds))
        .route("/worlds/by-name/{name}", get(move |app, path| read_world_by_name(app, path, is_world_name)))
        .route(
            "/worlds/{worldId}",
            get(read_world).put(move |app, path, body| save_world(app, path, body, is_world_name)),
        )
        .route("/worlds/{worldId}/open", set_status("open"))
        .route("/worlds/{worldId}/close", set_status("closed"))
        .route("/worlds/{worldId}/drop-on-death", put(set_drop_on_death))
        .route(
            "/worlds/{worldId}/chests/{x}/{y}/{z}",
            get(read_chest)
                .put(move |app, path, body| save_chest(app, path, body, guard))
                .delete(move |app, path, body| delete_chest(app, path, body, guard)),
        )
        .merge(membership_routes::routes())
        .merge(name_routes::routes())
        .merge(access_routes::<WorldPlace>("/worlds/{worldId}", "/world-access-rules"))
}

struct WorldPlace;

impl AccessPlace for WorldPlace {
    const RULES: &'static RuleTable =
        &RuleTable { table: "universe_world_access", place_column: "world_id", place_table: "universe_worlds" };

    async fn find(app: &AppState, path: &PathNames) -> Result<Place> {
        let world = worlds::require_world(&app.db, &path.uuid("worldId")?).await?;
        Ok(Place { is_open: world.status == "open", id: world.id })
    }
}

async fn save_account(State(app): State<AppState>, path: PathNames) -> Result<Response> {
    let (created, account) = accounts::put(&app.db, &path.account()?, app.now()).await?;
    let status = if created { StatusCode::CREATED } else { StatusCode::OK };
    Ok((status, Json(json!({ "account": account }))).into_response())
}

async fn read_account(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let account = accounts::find(&app.db, &path.account()?).await?.ok_or_else(no_such_account)?;
    Ok(Json(json!({ "account": account })))
}

async fn set_limits(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let account = path.account()?;
    let mut fields = body.fields();
    let limits = Limits {
        inventory: fields.int("inventory_page_limit").min(1).max(1000).optional(),
        enderchest: fields.int("enderchest_page_limit").min(1).max(1000).optional(),
        personal_worlds: fields.int("personal_world_limit").min(0).max(MAX_PERSONAL_WORLDS).optional(),
    };
    let is_empty = fields.is_valid()
        && limits.inventory.is_none()
        && limits.enderchest.is_none()
        && limits.personal_worlds.is_none();
    fields.strict();
    if is_empty {
        fields.issue("", "Give at least one limit.");
    }
    fields.finish()?;

    let account = accounts::set_limits(&app.db, &account, limits, app.now()).await?.ok_or_else(no_such_account)?;
    Ok(Json(json!({ "account": account })))
}

async fn add_personal_worlds(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let account = path.account()?;
    let mut fields = body.fields();
    let amount = fields.int("add").min(1).max(MAX_PERSONAL_WORLDS).required();
    fields.strict();
    fields.finish()?;
    let account = accounts::add_personal_worlds(&app.db, &account, amount, app.now()).await?;
    Ok(Json(json!({ "account": account })))
}

fn no_such_account() -> Error {
    Error::not_found("account_not_found", "No such account.")
}

async fn acquire_session(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    let stale_seconds = fields.int("stale_seconds").min(1).max(3600).default(30);
    let is_renewal = fields.boolean("renew").default(false);
    fields.strict();
    fields.finish()?;

    let (account, now) = (path.account()?, app.now());
    if is_renewal {
        let lock = sessions::renew(&app.db, &account, &server_id, now).await?.ok_or_else(sessions::session_lost)?;
        return Ok(Json(json!({ "session": lock })));
    }
    let holder = sessions::acquire(&app.db, &account, &server_id, stale_seconds, now).await?;
    if holder.server_id != server_id {
        let details = json!({ "held_by": holder.server_id, "locked_at": holder.locked_at });
        return Err(Error::conflict("session_held", "Another server holds this account.").with(details));
    }
    Ok(Json(json!({ "session": holder })))
}

async fn release_session(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let server_id = uuid(fields.text("server_id")).required();
    fields.strict();
    fields.finish()?;
    let released = sessions::release(&app.db, &path.account()?, &server_id).await?;
    Ok(Json(json!({ "released": released })))
}

async fn list_worlds(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "worlds": worlds::list(&app.db).await? })))
}

async fn read_world_by_name(
    State(app): State<AppState>,
    path: PathNames,
    is_world_name: NameRule,
) -> Result<Json<Value>> {
    let name = path.text("name");
    if name.len() > MAX_WORLD_NAME || !is_world_name(name) {
        return Err(Error::bad_request("invalid_world_name", "name is not a world name."));
    }
    Ok(Json(json!({ "world": worlds::find_by_name(&app.db, name).await? })))
}

async fn read_world(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    Ok(Json(json!({ "world": worlds::require_world(&app.db, &path.uuid("worldId")?).await? })))
}

async fn save_world(
    State(app): State<AppState>,
    path: PathNames,
    body: JsonBody,
    is_world_name: NameRule,
) -> Result<Json<Value>> {
    let id = path.uuid("worldId")?;
    let mut fields = body.fields();
    let world = NewWorld {
        world_name: fields
            .text("world_name")
            .max(MAX_WORLD_NAME)
            .check(|name| is_world_name(name), "Not a world name.")
            .required(),
        environment: fields.choice("environment", &["normal", "nether", "the_end", "void"]).default("normal"),
        owner: owner(&mut fields),
    };
    fields.finish()?;
    Ok(Json(json!({ "world": worlds::put(&app.db, &id, world, app.now()).await? })))
}

/// The owner of a world or a realm: both parts, or neither for one of the server. The last
/// fields of their object.
pub fn owner(fields: &mut Fields<'_>) -> Option<AccountKey> {
    let account_type = account_type(fields.text("account_type")).nullish();
    let account_uuid = uuid(fields.text("account_uuid")).nullish();
    let is_half = fields.is_valid() && account_type.is_some() != account_uuid.is_some();
    fields.strict();
    if is_half {
        fields.issue("account_uuid", "account_type and account_uuid are given together or not at all.");
    }
    Some(AccountKey { account_type: account_type?, account_uuid: account_uuid? })
}

async fn set_world_status(State(app): State<AppState>, path: PathNames, status: &'static str) -> Result<Json<Value>> {
    let world = worlds::set_status(&app.db, &path.uuid("worldId")?, status, app.now()).await?;
    Ok(Json(json!({ "world": world })))
}

async fn set_drop_on_death(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let id = path.uuid("worldId")?;
    let mut fields = body.fields();
    let is_dropped = fields.boolean("drop_on_death").required();
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "world": worlds::set_drop_on_death(&app.db, &id, is_dropped, app.now()).await? })))
}

fn block(path: &PathNames) -> Result<Block> {
    Ok(Block {
        world_id: path.uuid("worldId")?,
        x: path.coordinate("x")?,
        y: path.coordinate("y")?,
        z: path.coordinate("z")?,
    })
}

async fn read_chest(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let chest = chests::find(&app.db, &block(&path)?).await?.ok_or_else(no_such_chest)?;
    Ok(Json(json!({ "chest": chest })))
}

async fn save_chest(
    State(app): State<AppState>,
    path: PathNames,
    body: JsonBody,
    guard: WorldGuard,
) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let contents = contents(fields.text("contents")).required();
    let server_id = uuid(fields.text("server_id")).nullish();
    fields.strict();
    fields.finish()?;
    let writer = WorldWriter { guard, server_id };
    let chest = chests::put(&app.db, &block(&path)?, &contents, &writer, app.now()).await?;
    Ok(Json(json!({ "chest": chest })))
}

async fn delete_chest(
    State(app): State<AppState>,
    path: PathNames,
    body: JsonBody,
    guard: WorldGuard,
) -> Result<Json<Value>> {
    let server_id = match body.value {
        None => None,
        Some(_) => {
            let mut fields = body.fields();
            let server_id = uuid(fields.text("server_id")).nullish();
            fields.strict();
            fields.finish()?;
            server_id
        }
    };
    let writer = WorldWriter { guard, server_id };
    let is_deleted = chests::delete(&app.db, &block(&path)?, &writer, app.now()).await?;
    Ok(Json(json!({ "deleted": is_deleted })))
}

fn no_such_chest() -> Error {
    Error::not_found("chest_not_found", "No chest is stored at this block.")
}
