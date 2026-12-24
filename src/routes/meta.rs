//! What a client needs to know about this deployment before anybody signed in.

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/meta", get(meta))
}

/// Answers the password of the demo account on purpose: the operator published it by
/// turning the account on. Without one there is nothing to answer.
async fn meta(State(app): State<AppState>) -> Response {
    let demo = app.config.demo_account.as_ref();
    Json(json!({ "demo_account": demo.map(|demo| json!({ "email": demo.email, "password": demo.password })) }))
        .into_response()
}
