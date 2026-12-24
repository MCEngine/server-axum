//! MCAgentsChat: the routes under `/api/mcagents-chat`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
