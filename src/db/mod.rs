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
pub use statement::{Insert, Merge, Sql, Statement, Update, insert, sql, update};
pub use value::Value;

/// Whether a statement failed because another row holds one of its unique values.
pub fn is_unique_violation(error: &Error) -> bool {
    error.as_database_error().is_some_and(|error| error.is_unique_violation())
}
