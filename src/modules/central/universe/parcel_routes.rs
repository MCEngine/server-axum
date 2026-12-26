//! The routes of items on their way, and how a request names them.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::contents::contents;
use super::page_routes::PageFamily;
use super::parcels::{Claim, Destination, NewParcel};
use super::path::PathNames;
use super::world_guard::WorldGuard;
use crate::error::Result;
use crate::http::{Fields, JsonBody, Slot};
use crate::modules::central::http::{AccountKey, account_type, uuid};
use crate::state::AppState;

const MAX_LIST: usize = 5000;

/// `/item-parcels/claim`, `/item-parcels/finish` and `/item-parcels/claimed`.
pub fn parcel_routes<F: PageFamily>(guard: WorldGuard) -> Router<AppState> {
    let claim = move |app: State<AppState>, body: JsonBody| claim::<F>(app, body, guard);
    Router::new()
        .route("/item-parcels/claim", post(claim))
        .route("/item-parcels/finish", post(finish::<F>))
        .route("/item-parcels/claimed", get(claimed::<F>))
}

/// `GET {base}/accounts/{accountType}/{accountUuid}/item-parcels`.
pub async fn list<F: PageFamily>(State(app): State<AppState>, path: PathNames) -> Result<Json<Value>> {
    let realm_id = F::realm(&app, &path).await?;
    let parcels = F::TABLES.parcels.of_account(&app.db, &path.account()?, realm_id.as_deref()).await?;
    Ok(Json(json!({ "item_parcels": parcels })))
}

async fn claim<F: PageFamily>(State(app): State<AppState>, body: JsonBody, guard: WorldGuard) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let claim = Claim {
        guard,
        server_id: uuid(fields.text("server_id")).nullish(),
        claimed_by: uuid(fields.text("claimed_by")).required(),
        world_ids: ids(fields.field("world_ids")),
        known: ids(fields.field("known")),
    };
    fields.strict();
    fields.finish()?;
    Ok(Json(json!({ "item_parcels": F::TABLES.parcels.claim(&app.db, claim, app.now()).await? })))
}

async fn finish<F: PageFamily>(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let claimed_by = uuid(fields.text("claimed_by")).required();
    let ids = ids(fields.field("ids"));
    fields.strict();
    fields.finish()?;
    F::TABLES.parcels.finish(&app.db, &claimed_by, &ids, app.now()).await?;
    Ok(Json(json!({ "finished": true })))
}

async fn claimed<F: PageFamily>(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "item_parcels": F::TABLES.parcels.claimed(&app.db).await? })))
}

pub fn ids(field: Slot<'_>) -> Vec<String> {
    field.list().max(MAX_LIST).each(|id| uuid(id.text()).required()).default(Vec::new())
}

/// An account as an object, `{account_type, account_uuid}`.
pub fn account(field: Slot<'_>) -> Option<AccountKey> {
    let read = |account: &mut Fields<'_>| {
        let key = AccountKey {
            account_type: account_type(account.text("account_type")).required(),
            account_uuid: uuid(account.text("account_uuid")).required(),
        };
        account.strict();
        key
    };
    field.object(read).nullish()
}

/// Parcels to send. Each names the account that gets it, or the block where it falls.
pub fn parcels(field: Slot<'_>, has_realms: bool) -> Vec<NewParcel> {
    let parcel = |item: Slot<'_>| {
        item.object(|parcel| {
            let id = uuid(parcel.text("id")).required();
            let contents = contents(parcel.text("contents")).required();
            let destination = match account(parcel.field("account")) {
                Some(account) => {
                    let realm_id = has_realms.then(|| uuid(parcel.text("realm_id")).required());
                    Destination::Account { account, realm_id }
                }
                None => block(parcel),
            };
            parcel.strict();
            NewParcel { id, destination, contents }
        })
        .required()
    };
    field.list().max(MAX_LIST).each(parcel).default(Vec::new())
}

fn block(parcel: &mut Fields<'_>) -> Destination {
    Destination::Block {
        world_id: uuid(parcel.text("world_id")).required(),
        x: coordinate(parcel, "x"),
        y: coordinate(parcel, "y"),
        z: coordinate(parcel, "z"),
        is_dropped: parcel.boolean("is_dropped").default(false),
    }
}

fn coordinate(parcel: &mut Fields<'_>, name: &str) -> i64 {
    parcel.int(name).min(-999_999_999).max(999_999_999).required()
}
