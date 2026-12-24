//! Many servers that share the worlds of one network: which of them run, which one has a
//! world loaded, and the tickets a player travels between them with.

pub mod leases;
mod liveness;
mod registry;
mod routes;
mod tickets;

pub use routes::routes;
