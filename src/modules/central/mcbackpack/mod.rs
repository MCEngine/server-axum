//! MCBackpack: the routes under `/api/mcbackpack`, the storage of the MCBackpack plugin.

mod repository;
mod routes;
mod service;

pub use routes::routes;
