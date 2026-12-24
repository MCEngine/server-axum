//! The central AI agent: the routes under `/api/mcagents` that answer and search.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
