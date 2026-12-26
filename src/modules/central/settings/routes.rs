//! `/api/mclibs/settings/{plugin}`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, Setting};
use crate::error::Result;
use crate::http::{JsonBody, Params};
use crate::state::AppState;

const MAX_PLUGIN: usize = 64;
const MAX_SETTING: usize = 190;

pub fn routes() -> Router<AppState> {
    Router::new().route("/settings/{plugin}", get(read).put(save).delete(remove))
}

async fn read(State(app): State<AppState>, Params(plugin): Params<String>) -> Result<Json<Value>> {
    Ok(Json(json!({ "settings": repository::all(&app.db, &plugin).await? })))
}

async fn save(State(app): State<AppState>, Params(plugin): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let row = Setting {
        setting: fields.text("setting").min(1).max(MAX_SETTING).required(),
        value: fields.text("value").min(1).required(),
    };
    fields.finish()?;
    repository::put(&app.db, &known_length(plugin)?, row, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(State(app): State<AppState>, Params(plugin): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let setting: String = fields.text("setting").min(1).max(MAX_SETTING).required();
    fields.finish()?;
    repository::delete(&app.db, &plugin, &setting).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn known_length(plugin: String) -> Result<String> {
    if plugin.chars().count() > MAX_PLUGIN {
        return Err(crate::error::Error::bad_request("invalid_plugin", "A plugin name has at most 64 characters."));
    }
    Ok(plugin)
}
