//! The record of what happened to accounts, products and servers.

mod routes;
mod service;

pub use routes::routes;
pub use service::{AuditEntry, AuditRow, AuditService, FleetAction, FleetEntry, FleetRow, SubjectType, Trail};
