//! One file per database driver: how it connects, binds a value and reads a row.
//!
//! Every `decode` answers the same JSON for the same stored data, so a record type
//! never has to know which driver read it.

pub mod mysql;
pub mod postgres;
pub mod sqlite;

use serde_json::Value;

/// Connections a server database gets at most.
const MAX_CONNECTIONS: u32 = 10;

/// SQLite stores a boolean as a number, so the column name says which one is meant:
/// `is_*` and `has_*`. The schema follows that rule.
fn number_or_flag(column: &str, number: i64) -> Value {
    if column.starts_with("is_") || column.starts_with("has_") { (number != 0).into() } else { number.into() }
}
