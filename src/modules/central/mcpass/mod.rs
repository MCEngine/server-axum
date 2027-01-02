//! MCPass: the routes under `/api/mcpass`, the storage of the MCPass plugin.

mod repository;
mod reward_routes;
mod rewards;
mod routes;
mod service;

pub use routes::routes;
