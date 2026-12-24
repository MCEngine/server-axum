//! The only place that knows which SQL provider runs.
//!
//! A repository writes portable SQL with `?` placeholders, binds every value, and reads
//! rows into structs that derive `Deserialize`. See `connection` for how to run a
//! statement and `statement` for how to build one.

mod connection;
mod engine;
mod migrator;
mod provider;
mod statement;
mod value;

pub use connection::{Db, Tx};
pub use migrator::{migrate_to, migrate_to_latest};
pub use sqlx::Error;
pub use statement::{Insert, Sql, Statement, Update, insert, sql, update};
pub use value::Value;
