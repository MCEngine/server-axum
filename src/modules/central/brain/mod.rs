//! The central brain: an agent of its own, apart from the one each game server runs, that
//! answers what needs the whole network or the web.
//!
//! It searches the pages an operator adds and the log of MCLog, and searches the web
//! through the model. The key of the caller pays for every call and is never stored.

mod llm;
mod repository;
mod routes;
mod service;
mod tools;

pub use routes::routes;
