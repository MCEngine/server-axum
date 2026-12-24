//! MCAchievement: the routes under `/api/mcachievement`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}
