//! `/v1/skills`, `/v1/runes`, and the slots of a player under `/v1/identities/{uuid}`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{MethodRouter, delete, get, put};
use axum::{Json, Router};
use serde_json::{Map, Value};

use super::super::code;
use super::repository::{self, CatalogueEntry, Filled, Item, SlotKind};
use crate::error::{Error, Result};
use crate::http::{JsonBody, Params};
use crate::modules::central::http::{int_param, uuid_param};
use crate::state::AppState;

type SlotPath = Params<(String, String)>;

pub fn routes() -> Router<AppState> {
    use SlotKind::{Runes, Skills};
    Router::new()
        .route("/skills", catalogue(Skills))
        .route("/runes", catalogue(Runes))
        .route("/runes/{code}", delete(remove_rune))
        .route("/identities/{uuid}/skills", get(|state, uuid| equipped(Skills, state, uuid)))
        .route("/identities/{uuid}/runes", get(|state, uuid| equipped(Runes, state, uuid)))
        .route("/identities/{uuid}/skills/{slot}", put(equip_skill))
        .route("/identities/{uuid}/runes/{slot}", put(equip_rune))
}

fn catalogue(kind: SlotKind) -> MethodRouter<AppState> {
    get(move |state| list(kind, state)).post(move |state, body| add(kind, state, body))
}

async fn add(kind: SlotKind, State(app): State<AppState>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let entry = CatalogueEntry {
        system_code: code(fields.text("systemCode")).required(),
        display_name: fields.text("displayName").min(1).max(255).required(),
        item: fields.text("item").nullish(),
    };
    fields.finish()?;
    repository::save_entry(&app.db, kind, entry, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list(kind: SlotKind, State(app): State<AppState>) -> Result<Json<Vec<CatalogueEntry>>> {
    Ok(Json(repository::catalogue(&app.db, kind).await?))
}

async fn remove_rune(State(app): State<AppState>, Params(code): Params<String>) -> Result<StatusCode> {
    if !repository::delete_entry(&app.db, SlotKind::Runes, &code).await? {
        return Err(Error::not_found("rune_not_found", "There is no rune with this code."));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// What a player has equipped, by the number of the slot.
async fn equipped(kind: SlotKind, State(app): State<AppState>, Params(uuid): Params<String>) -> Result<Json<Value>> {
    let rows = repository::equipped(&app.db, kind, &uuid_param("uuid", &uuid)?).await?;
    let slots: Map<_, _> = rows.into_iter().map(|row| (row.slot.to_string(), row.item_code.into())).collect();
    Ok(Json(slots.into()))
}

/// A skill is a whole serialized item, bounded only by the size of the request.
async fn equip_skill(State(app): State<AppState>, path: SlotPath, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let item = fields.text("skillItem").nullable();
    let skill_code = fields.text("skill_code").min(1).max(255).nullish();
    let expects_empty = fields.boolean("expect_empty").default(false);
    fields.finish()?;
    let item = item.map(|item_code| Item { item_code, skill_code });
    equip(app, SlotKind::Skills, path, item, expects_empty).await
}

/// A rune is a code.
async fn equip_rune(State(app): State<AppState>, path: SlotPath, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let item = fields.text("runeCode").max(255).nullable();
    let expects_empty = fields.boolean("expect_empty").default(false);
    fields.finish()?;
    let item = item.map(|item_code| Item { item_code, skill_code: None });
    equip(app, SlotKind::Runes, path, item, expects_empty).await
}

/// Replaces what the slot holds, or clears it without an item. With `expects_empty` it only
/// fills an empty slot, with an item that is in no other one. A skill with a code is never in
/// two slots.
async fn equip(
    app: AppState,
    kind: SlotKind,
    Params((uuid, slot)): SlotPath,
    item: Option<Item>,
    expects_empty: bool,
) -> Result<StatusCode> {
    let (player, slot) = (uuid_param("uuid", &uuid)?, int_param("slot", &slot)?);
    match item {
        Some(item) if expects_empty || item.skill_code.is_some() => {
            match repository::equip_once(&app.db, kind, &player, slot, &item, expects_empty, app.now()).await? {
                Filled::Yes => {}
                Filled::SlotTaken => return Err(Error::conflict("slot_taken", "This slot holds something already.")),
                Filled::AlreadyEquipped => {
                    return Err(Error::conflict("already_equipped", "Another slot holds this already."));
                }
            }
        }
        Some(item) => repository::equip(&app.db, kind, &player, slot, &item, app.now()).await?,
        None => repository::clear(&app.db, kind, &player, slot).await?,
    }
    Ok(StatusCode::NO_CONTENT)
}
