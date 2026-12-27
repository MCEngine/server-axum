//! The event log, world stays and metrics of MCMultiverse and MCRealm.
//!
//! The plugins calculate the reports. This stores what happened once, however often a batch
//! arrives, and answers it in pages.

mod fields;
mod queries;
mod records;
mod routes;
mod server_types;
mod servers;
mod tables;
mod work;

pub use routes::activity_routes;
pub use tables::{ActivityFamily, ActivityTables};
