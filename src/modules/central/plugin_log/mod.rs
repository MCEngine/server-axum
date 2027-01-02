//! The event log and the audit log of every plugin, which MCLibs writes and reads.
//!
//! MCMultiverse and MCRealm keep theirs with their visits and metrics in [`super::activity`].

mod fields;
mod repository;
mod routes;
mod statistics;

pub use routes::routes;
