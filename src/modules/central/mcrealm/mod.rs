//! MCRealm: the routes under `/api/mcrealm`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
