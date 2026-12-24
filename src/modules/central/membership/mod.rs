//! MCMembership: the routes under `/api/mcmembership`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
