//! `/api/mcpackage/servers/{serverId}/packages`.
//!
//! The id of a project travels in the body or the query, because a GitHub project is
//! `owner/repo`, which a path segment cannot carry.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::repository::{self, Package};
use crate::error::Result;
use crate::http::{Fields, JsonBody, Params, Query, Validated};
use crate::modules::central::http::uuid_param;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/servers/{server_id}/packages", get(list).put(record).delete(remove))
}

fn platform<'a>(fields: &'a mut Fields<'_>) -> Validated<'a, String> {
    fields.text("platform").trim().lower().min(1).max(32)
}

async fn list(State(app): State<AppState>, Params(server): Params<String>, query: Query) -> Result<Json<Value>> {
    let mut fields = query.fields();
    let platform = platform(&mut fields).optional();
    fields.finish()?;
    let packages = repository::list(&app.db, &uuid_param("serverId", &server)?, platform.as_deref()).await?;
    Ok(Json(json!({ "packages": packages })))
}

async fn record(State(app): State<AppState>, Params(server): Params<String>, body: JsonBody) -> Result<StatusCode> {
    let mut fields = body.fields();
    let package = Package {
        platform: platform(&mut fields).required(),
        project_id: fields.text("project_id").min(1).max(255).required(),
        version_id: fields.text("version_id").max(255).default(String::new()),
        version: fields.text("version").max(255).default(String::new()),
        file_name: fields.text("file_name").max(255).default(String::new()),
        installed_at: fields.text("installed_at").max(64).default(String::new()),
    };
    fields.finish()?;
    repository::record(&app.db, &uuid_param("serverId", &server)?, package, app.now()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A record that is not there answers the same, so a repeated uninstall does not fail.
async fn remove(State(app): State<AppState>, Params(server): Params<String>, query: Query) -> Result<StatusCode> {
    let mut fields = query.fields();
    let platform = platform(&mut fields).required();
    let project = fields.text("project_id").min(1).max(255).required();
    fields.finish()?;
    repository::remove(&app.db, &uuid_param("serverId", &server)?, &platform, &project).await?;
    Ok(StatusCode::NO_CONTENT)
}
