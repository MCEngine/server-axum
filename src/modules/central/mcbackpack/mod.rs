//! MCBackpack: the routes under `/api/mcbackpack`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
