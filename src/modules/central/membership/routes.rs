//! `/api/mcmembership/titles` and `/api/mcmembership/memberships`.

use axum::extract::State;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::history;
use super::repository::{self, Owner, Title};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Params, Query};
use crate::modules::central::http::{uuid, uuid_param};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/titles", get(titles).post(create_title))
        .route("/titles/{id}", put(update_title))
        .route("/titles/delete", post(delete_title))
        .route("/titles/holders", get(holders))
        .route("/memberships", get(list).put(save))
        .route("/memberships/find", get(find))
        .route("/memberships/archive", post(archive))
        .route("/memberships/expire", post(expire))
        .route("/memberships/history", get(receipts))
        .route("/memberships/counts", get(counts))
}

fn owner(fields: &mut Fields<'_>) -> Owner {
    Owner {
        account_type: fields.text("account_type").trim().min(1).max(100).required(),
        account_uuid: fields.text("account_uuid").trim().min(1).max(64).required(),
    }
}

fn title_id(fields: &mut Fields<'_>) -> String {
    uuid(fields.text("title_id")).required()
}

/// What can change about a title: its name, display name and texture.
fn title_fields(fields: &mut Fields<'_>) -> (String, String, Option<String>) {
    let name = fields
        .text("name")
        .min(1)
        .max(50)
        .check(|name| name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_')), "Only a-z, 0-9 and _")
        .required();
    let display_name = fields.text("display_name").trim().min(1).max(64).required();
    (name, display_name, fields.text("texture").max(4000).nullable())
}

fn taken() -> Error {
    Error::conflict("title_name_taken", "Another title has this name.")
}

fn no_title() -> Error {
    Error::not_found("title_not_found", "No such title.")
}

async fn titles(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "titles": repository::titles(&app.db).await? })))
}

async fn create_title(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let id = uuid(fields.text("id")).required();
    let (name, display_name, texture) = title_fields(&mut fields);
    fields.finish()?;
    let title = Title { id, name, display_name, texture, created_at: app.now() };
    if !repository::create_title(&app.db, &title).await? {
        return Err(taken());
    }
    Ok(Json(json!({ "title": title })))
}

async fn update_title(State(app): State<AppState>, Params(id): Params<String>, body: JsonBody) -> Result<Json<Value>> {
    let id = uuid_param("id", &id)?;
    let mut fields = body.fields();
    let (name, display_name, texture) = title_fields(&mut fields);
    fields.finish()?;
    if repository::title(&app.db, &id).await?.is_none() {
        return Err(no_title());
    }
    if !repository::update_title(&app.db, &id, &name, &display_name, texture.as_ref()).await? {
        return Err(taken());
    }
    Ok(Json(json!({ "title": repository::title(&app.db, &id).await? })))
}

async fn delete_title(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let id = uuid(fields.text("id")).required();
    fields.finish()?;
    Ok(Json(json!({ "deleted": repository::delete_title(&app.db, &id, app.now()).await? })))
}

async fn holders(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let id = uuid(fields.text("id")).required();
    let limit = fields.query_int("limit").default(100);
    fields.finish()?;
    let limit = u32::try_from(limit.clamp(1, 500)).unwrap_or(100);
    Ok(Json(json!({ "memberships": repository::holders(&app.db, &id, limit, app.now()).await? })))
}

async fn save(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let (owner, title_id) = (owner(&mut fields), title_id(&mut fields));
    let ended_at = fields.text("ended_time").datetime().nullable();
    let given_by = fields.text("given_by").max(64).optional();
    fields.finish()?;
    let title = repository::title(&app.db, &title_id).await?.ok_or_else(no_title)?;
    repository::save(&app.db, &owner, &title, ended_at, given_by.as_ref(), app.now()).await?;
    Ok(Json(json!({ "membership": repository::find(&app.db, &owner, &title_id).await? })))
}

async fn find(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let (owner, title_id) = (owner(&mut fields), title_id(&mut fields));
    fields.finish()?;
    let membership = repository::find(&app.db, &owner, &title_id)
        .await?
        .ok_or_else(|| Error::not_found("membership_not_found", "No such membership."))?;
    Ok(Json(json!({ "membership": membership })))
}

async fn list(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let owner = owner(&mut fields);
    fields.finish()?;
    Ok(Json(json!({ "memberships": repository::list(&app.db, &owner).await? })))
}

async fn archive(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let (owner, title_id) = (owner(&mut fields), title_id(&mut fields));
    fields.finish()?;
    Ok(Json(json!({ "archived": repository::archive(&app.db, &owner, &title_id, None, app.now()).await? })))
}

async fn expire(State(app): State<AppState>) -> Result<Json<Value>> {
    Ok(Json(json!({ "memberships": repository::expire(&app.db, app.now()).await? })))
}

fn history_filter(query: &Query) -> Result<history::Filter> {
    let mut fields = query.fields();
    let filter = history::Filter {
        account_type: fields.text("account_type").trim().min(1).max(100).optional(),
        account_uuid: fields.text("account_uuid").trim().min(1).max(64).optional(),
        title_id: uuid(fields.text("title_id")).optional(),
        limit: u32::try_from(fields.query_int("limit").min(1).max(500).default(100)).unwrap_or(100),
    };
    fields.finish()?;
    Ok(filter)
}

async fn receipts(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    Ok(Json(json!({ "receipts": history::receipts(&app.db, &history_filter(&query)?).await? })))
}

async fn counts(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    Ok(Json(json!({ "counts": history::counts(&app.db, &history_filter(&query)?).await? })))
}
