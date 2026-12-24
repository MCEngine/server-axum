//! MCAgents: the routes under `/api/mcagents` that store its data.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
