//! The record of what happened to accounts, products and servers.

mod service;

use axum::Router;

use crate::state::AppState;

pub use service::{AuditEntry, AuditRow, AuditService, FleetAction, FleetEntry, FleetRow, SubjectType};

pub fn routes() -> Router<AppState> {
    Router::new()
}
