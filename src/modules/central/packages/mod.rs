//! MCPackage: the routes under `/api/mcpackage`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
