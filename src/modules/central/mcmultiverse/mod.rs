//! MCMultiverse: the routes under `/api/mcmultiverse`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
