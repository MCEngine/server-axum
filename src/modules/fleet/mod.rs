//! Minecraft servers, what they run, and what they should run.

mod repository;
mod routes;
mod service;

pub use routes::routes;
pub use service::FleetService;
