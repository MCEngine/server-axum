//! The settings of every plugin, which MCLibs reads and writes, so the game servers of a
//! network share them. MCLibs encrypts the secret ones before they get here.

mod repository;
mod routes;

pub use routes::routes;
