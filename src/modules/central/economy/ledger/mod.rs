//! `POST /api/economy`: accounts, currencies, wallets and the log of MCEconomy.

mod repository;
mod routes;

pub use routes::handle;
