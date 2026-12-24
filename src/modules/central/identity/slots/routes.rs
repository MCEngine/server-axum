//! `/v1/skills`, `/v1/runes`, and the slots of a player under `/v1/identities/{uuid}`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{MethodRouter, get, put};
use axum::{Json, Router};
use serde_json::{Map, Value};

use super::super::code;
use super::repository::{self, CatalogueEntry, SlotKind};
use crate::error::Result;
use crate::http::{JsonBody, Params};
use crate::modules::central::http::{int_param, uuid_param};
use crate::state::AppState;

type SlotPath = Params<(String, String)>;

pub fn routes() -> Router<AppState> {
    use SlotKind::{Runes, Skills};
    Router::new()
        .route("/skills", catalogue(Skills))
        .route("/runes", catalogue(Runes))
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
    fields.finish()?;
    equip(app, SlotKind::Skills, path, item).await
}

/// A rune is a code.
async fn equip_rune(State(app): State<AppState>, path: SlotPath, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let item = fields.text("runeCode").max(255).nullable();
    fields.finish()?;
    equip(app, SlotKind::Runes, path, item).await
}

/// Replaces what the slot holds, or clears it without an item.
async fn equip(
    app: AppState,
    kind: SlotKind,
    Params((uuid, slot)): SlotPath,
    item: Option<String>,
) -> Result<StatusCode> {
    let (player, slot) = (uuid_param("uuid", &uuid)?, int_param("slot", &slot)?);
    match item {
        Some(item) => repository::equip(&app.db, kind, &player, slot, &item, app.now()).await?,
        None => repository::clear(&app.db, kind, &player, slot).await?,
    }
    Ok(StatusCode::NO_CONTENT)
}
