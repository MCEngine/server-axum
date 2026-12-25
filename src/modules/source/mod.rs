//! External sources: this server fetches an artifact, so a Minecraft server never has to
//! trust another host than this one, nor a checksum it did not get from here.

mod references;
mod repository;
mod routes;
mod service;
mod slots;

pub use routes::routes;
