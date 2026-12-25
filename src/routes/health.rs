//! What an orchestrator asks.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/health", get(live)).route("/health/ready", get(ready))
}

/// Checks nothing on purpose: a process that fails this is restarted, and a restart does
/// not fix an unreachable database.
async fn live() -> Response {
    Json(json!({ "status": "ok" })).into_response()
}

/// Checks every dependency, so an outage takes this instance out of rotation.
async fn ready(State(app): State<AppState>) -> Response {
    let (status, name, check) = match app.db.ping().await {
        Ok(()) => (StatusCode::OK, "ready", json!({ "name": "database", "ok": true })),
        Err(error) => {
            // Anybody may ask, and the message can name a host or a user.
            app.logger.error("the database does not answer", json!({ "error": error.to_string() }));
            (StatusCode::SERVICE_UNAVAILABLE, "not_ready", json!({ "name": "database", "ok": false }))
        }
    };
    (status, Json(json!({ "status": name, "checks": [check] }))).into_response()
}
