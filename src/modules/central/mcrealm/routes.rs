//! The routes of realm types, realms and their universes, and the pages an account has in each realm.

use std::sync::LazyLock;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use regex::Regex;
use serde_json::{Value, json};
use uuid::Uuid;

use super::realm_types;
use super::realms::{self, NewRealm, RealmEdit};
use super::universes;
use crate::error::{Error, Result};
use crate::http::{JsonBody, Validated};
use crate::modules::central::access::RuleTable;
use crate::modules::central::http::uuid;
use crate::modules::central::universe::{
    AccessPlace, PageFamily, PageTables, ParcelTable, PathNames, Place, WorldGuard, access_routes, delete_routes,
    is_folder_name, owner, page_routes, parcel_routes,
};
use crate::state::AppState;

static SYSTEM_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z][a-z0-9_]{0,49}$").expect("a pattern"));
static REALM_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_\-]{0,63}$").expect("a pattern"));

pub fn routes() -> Router<AppState> {
    let set_status =
        |status: &'static str| post(move |app: State<AppState>, path: PathNames| set_realm_status(app, path, status));
    Router::new()
        .route("/realm-types", get(list_realm_types))
        .route("/realm-types/{code}", put(save_realm_type))
        .route("/realms", get(list_realms).post(create_realm))
        .route("/realms/{realmId}", get(read_realm).patch(edit_realm))
        .route("/realms/{realmId}/open", set_status("open"))
        .route("/realms/{realmId}/close", set_status("closed"))
        .route("/realms/{realmId}/universes", post(create_universe))
        .route("/realms/{realmId}/universes/{universeId}", delete(delete_universe))
        .route("/universes", get(list_universes))
        .route("/universes/{universeId}/worlds/{worldId}", put(assign_world))
        .route("/universe-worlds", get(list_world_places))
        .route("/worlds/{worldId}/universe", get(read_universe_of_world))
        .route("/worlds/{worldId}/realm", get(read_realm_of_world))
        .merge(access_routes::<RealmPlace>("/realms/{realmId}", "/realm-access-rules"))
        .merge(page_routes::<RealmPages>("/realms/{realmId}"))
        .merge(delete_routes::<RealmPages>())
        .merge(parcel_routes::<RealmPages>(WorldGuard::Lease))
        .route("/accounts/{accountType}/{accountUuid}/realms", get(list_realms_of_account))
}

struct RealmPlace;

impl AccessPlace for RealmPlace {
    const RULES: &'static RuleTable =
        &RuleTable { table: "mcrealm_realm_access", place_column: "realm_id", place_table: "mcrealm_realms" };

    async fn find(app: &AppState, path: &PathNames) -> Result<Place> {
        let realm = realms::require_realm(&app.db, &path.uuid("realmId")?).await?;
        Ok(Place { is_open: realm.status == "open", id: realm.id })
    }
}

/// An account has other pages in every realm, so nothing crosses from one to another.
struct RealmPages;

impl PageFamily for RealmPages {
    const TABLES: &'static PageTables = &PageTables {
        inventory: "mcrealm_account_inventory",
        enderchest: "mcrealm_account_enderchest",
        page_key: &["realm_id", "account_type", "account_uuid", "page_number"],
        equipment: "mcrealm_account_equipment",
        equipment_key: &["realm_id", "account_type", "account_uuid"],
        parcels: ParcelTable { name: "mcrealm_item_parcels", has_realms: true },
    };

    async fn realm(app: &AppState, path: &PathNames) -> Result<Option<String>> {
        Ok(Some(realms::require_realm(&app.db, &path.uuid("realmId")?).await?.id))
    }
}

fn system_code(field: Validated<'_, String>) -> Validated<'_, String> {
    field.matches(&SYSTEM_CODE, "Not a system code.")
}

fn realm_name(field: Validated<'_, String>) -> Validated<'_, String> {
    field.matches(&REALM_NAME, "Not a realm name.")
}

fn display_name(field: Validated<'_, String>) -> Validated<'_, String> {
    field.trim().min(1).max(64)
}

async fn list_realm_types(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "realm_types": realm_types::list(&app.db).await? })))
}

async fn save_realm_type(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let code = path.text("code");
    if !SYSTEM_CODE.is_match(code) {
        return Err(Error::bad_request("invalid_system_code", "code is not a system code."));
    }
    let mut fields = body.fields();
    let display_name = display_name(fields.text("display_name")).required();
    fields.strict();
    fields.finish()?;
    let realm_type = realm_types::put(&app.db, code, &display_name, app.now()).await?;
    Ok(Json(json!({ "realm_type": realm_type })))
}

async fn list_realms(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "realms": realms::list(&app.db).await? })))
}

/// The realms that store something of an account.
async fn list_realms_of_account(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    Ok(Json(json!({ "realm_ids": realms::ids_of_account(&app.db, &path.account()?).await? })))
}

async fn create_realm(State(app): State<AppState>, body: JsonBody) -> Result<Response> {
    let mut fields = body.fields();
    let new = NewRealm {
        id: uuid(fields.text("id")).optional().unwrap_or_else(|| Uuid::new_v4().to_string()),
        realm_type: system_code(fields.text("realm_type")).required(),
        realm_name: realm_name(fields.text("realm_name")).required(),
        display_name: display_name(fields.text("display_name")).required(),
        owner: owner(&mut fields),
    };
    fields.finish()?;
    let realm = realms::create(&app.db, &new, app.now()).await?;
    Ok((StatusCode::CREATED, Json(json!({ "realm": realm }))).into_response())
}

async fn read_realm(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    Ok(Json(json!({ "realm": realms::require_realm(&app.db, &path.uuid("realmId")?).await? })))
}

async fn edit_realm(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Json<Value>> {
    let id = path.uuid("realmId")?;
    let mut fields = body.fields();
    let edit = RealmEdit {
        realm_name: realm_name(fields.text("realm_name")).optional(),
        display_name: display_name(fields.text("display_name")).optional(),
    };
    let is_empty = fields.is_valid() && edit.realm_name.is_none() && edit.display_name.is_none();
    fields.strict();
    if is_empty {
        fields.issue("", "Give realm_name, display_name, or both.");
    }
    fields.finish()?;
    Ok(Json(json!({ "realm": realms::edit(&app.db, &id, edit, app.now()).await? })))
}

async fn set_realm_status(State(app): State<AppState>, path: PathNames, status: &'static str) -> Result<Json<Value>> {
    let realm = realms::set_status(&app.db, &path.uuid("realmId")?, status, app.now()).await?;
    Ok(Json(json!({ "realm": realm })))
}

async fn list_universes(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "universes": universes::list(&app.db).await? })))
}

async fn create_universe(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<Response> {
    let realm_id = path.uuid("realmId")?;
    let mut fields = body.fields();
    let id = uuid(fields.text("id")).optional().unwrap_or_else(|| Uuid::new_v4().to_string());
    let name = fields.text("universe_name").matches(&REALM_NAME, "Not a universe name.").required();
    fields.strict();
    fields.finish()?;
    let universe = universes::create(&app.db, &id, &realm_id, &name, app.now()).await?;
    Ok((StatusCode::CREATED, Json(json!({ "universe": universe }))).into_response())
}

async fn delete_universe(State(app): State<AppState>, path: PathNames) -> Result<StatusCode> {
    universes::delete(&app.db, &path.uuid("realmId")?, &path.uuid("universeId")?).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn assign_world(State(app): State<AppState>, path: PathNames, body: JsonBody) -> Result<StatusCode> {
    let (universe_id, world_id) = (path.uuid("universeId")?, path.uuid("worldId")?);
    let mut fields = body.fields();
    let name = fields.text("world_name").max(64).check(|name| is_folder_name(name), "Not a world name.").required();
    fields.strict();
    fields.finish()?;
    universes::assign_world(&app.db, &universe_id, &world_id, &name, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_world_places(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "worlds": universes::list_places(&app.db).await? })))
}

async fn read_universe_of_world(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let (universe, world_name) = universes::universe_of_world(&app.db, &path.uuid("worldId")?).await?;
    Ok(Json(json!({ "universe": universe, "world_name": world_name })))
}

async fn read_realm_of_world(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    Ok(Json(json!({ "realm": realms::realm_of_world(&app.db, &path.uuid("worldId")?).await? })))
}
