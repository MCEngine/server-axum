//! `/api/mcmembership/memberships`.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, Owner};
use crate::error::{Error, Result};
use crate::http::{Fields, JsonBody, Query};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/memberships", get(list).put(save))
        .route("/memberships/find", get(find))
        .route("/memberships/archive", post(archive))
}

fn owner(fields: &mut Fields<'_>) -> Owner {
    Owner {
        account_type: fields.text("account_type").trim().min(1).max(100).required(),
        account_uuid: fields.text("account_uuid").trim().min(1).max(64).required(),
    }
}

fn kind(fields: &mut Fields<'_>) -> String {
    fields.text("type").trim().min(1).max(150).required()
}

async fn save(State(app): State<AppState>, body: JsonBody) -> Result<Json<Value>> {
    let mut fields = body.fields();
    let (owner, kind) = (owner(&mut fields), kind(&mut fields));
    let ended_at = fields.text("ended_time").datetime().nullable();
    fields.finish()?;
    let membership = repository::save(&app.db, owner, kind, ended_at, app.now()).await?;
    Ok(Json(json!({ "membership": membership })))
}

async fn find(State(app): State<AppState>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let (owner, kind) = (owner(&mut fields), kind(&mut fields));
    fields.finish()?;
    let membership = repository::find(&app.db, &owner, &kind)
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
    let (owner, kind) = (owner(&mut fields), kind(&mut fields));
    fields.finish()?;
    Ok(Json(json!({ "archived": repository::archive(&app.db, &owner, &kind, app.now()).await? })))
}
