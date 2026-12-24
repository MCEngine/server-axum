//! The log of MCLog, one for the whole network and embedded for search. The brain searches it
//! too.

mod repository;
mod routes;

pub use repository::search;
pub use routes::routes;
