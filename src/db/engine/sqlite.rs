//! SQLite through one connection.

use serde_json::Value as Json;
use sqlx::query::Query;
use sqlx::sqlite::{
    SqliteArguments, SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteRow,
};
use sqlx::{Error, Row, Sqlite, TypeInfo, ValueRef};

use crate::config::Config;
use crate::db::value::Value;
use crate::util::js;

/// One connection, so a second writer waits here instead of failing on a locked file,
/// and an in-memory database is the same one for every query.
///
/// Without WAL a reader blocks the writer, and without `foreign_keys` SQLite ignores
/// every reference in the schema.
pub fn connect(config: &Config) -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(config.sqlite_file())
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true);
    SqlitePoolOptions::new()
        .max_connections(1)
        .min_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_lazy_with(options)
}

pub fn bind(query: Query<'_, Sqlite, SqliteArguments>, value: Value) -> Query<'_, Sqlite, SqliteArguments> {
    match value {
        Value::Text(text) => query.bind(text),
        Value::Int(number) => query.bind(number),
        Value::Real(number) => query.bind(number),
        Value::Bool(flag) => query.bind(flag.map(i64::from)),
        Value::Time(at) => query.bind(at.map(|at| at.to_string())),
        Value::Json(json) => query.bind(json.map(|json| json.to_string())),
    }
}

pub fn decode(row: &SqliteRow, index: usize, column: &str) -> Result<Json, Error> {
    let raw = row.try_get_raw(index)?;
    if raw.is_null() {
        return Ok(Json::Null);
    }
    let kind = raw.type_info().name().to_owned();
    drop(raw);
    Ok(match kind.as_str() {
        "INTEGER" => super::number_or_flag(column, row.try_get_unchecked(index)?),
        "REAL" => js::json_number(row.try_get_unchecked(index)?),
        _ => row.try_get_unchecked::<String, _>(index)?.into(),
    })
}
