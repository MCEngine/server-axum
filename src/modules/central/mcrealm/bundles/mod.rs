//! World bundles: the zipped folder of a world, which an instance downloads before it loads
//! the world and uploads when it unloads it. The bytes are never unpacked here.

mod repository;
mod routes;

pub use routes::routes;
