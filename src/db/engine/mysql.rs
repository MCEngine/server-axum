//! MySQL and MariaDB.

use std::str::FromStr;

use serde_json::Value as Json;
use sqlx::mysql::{MySqlArguments, MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlRow};
use sqlx::query::Query;
use sqlx::{Error, Executor, MySql, Row, TypeInfo, ValueRef};
use time::PrimitiveDateTime;

use crate::config::Config;
use crate::db::value::Value;
use crate::util::clock::Timestamp;
use crate::util::js;

/// The session speaks UTC, so the time zone of the server never reaches a stored
/// `datetime`, and keeps the SQL mode the server is configured with.
///
/// Its transactions read what is committed, as those of PostgreSQL do. The default of
/// MySQL also locks the gap where a row is missing, so two requests that each add a row
/// would end in a deadlock.
pub fn connect(config: &Config) -> Result<MySqlPool, Error> {
    // The driver reads only this scheme, and both databases speak the same protocol.
    let url = match config.database_url.strip_prefix("mariadb://") {
        Some(rest) => format!("mysql://{rest}"),
        None => config.database_url.clone(),
    };
    let options = MySqlConnectOptions::from_str(&url)?
        .timezone(Some("+00:00".to_owned()))
        .pipes_as_concat(false)
        .no_engine_substitution(false);
    let pool = MySqlPoolOptions::new().max_connections(super::MAX_CONNECTIONS).after_connect(|connection, _| {
        Box::pin(
            async move { connection.execute("set session transaction isolation level read committed").await.map(drop) },
        )
    });
    Ok(pool.connect_lazy_with(options))
}

pub fn bind(query: Query<'_, MySql, MySqlArguments>, value: Value) -> Query<'_, MySql, MySqlArguments> {
    match value {
        Value::Text(text) => query.bind(text),
        Value::Int(number) => query.bind(number),
        Value::Real(number) => query.bind(number),
        Value::Bool(flag) => query.bind(flag),
        Value::Time(at) => query.bind(at.map(|at| {
            let at = at.utc();
            PrimitiveDateTime::new(at.date(), at.time())
        })),
        Value::Json(json) => query.bind(json.map(|json| json.to_string())),
    }
}

pub fn decode(row: &MySqlRow, index: usize, column: &str) -> Result<Json, Error> {
    let raw = row.try_get_raw(index)?;
    if raw.is_null() {
        return Ok(Json::Null);
    }
    let kind = raw.type_info().name().to_owned();
    Ok(match kind.as_str() {
        "BOOLEAN" => row.try_get_unchecked::<bool, _>(index)?.into(),
        "FLOAT" => js::json_number(row.try_get_unchecked::<f32, _>(index)?.into()),
        "DOUBLE" => js::json_number(row.try_get_unchecked(index)?),
        "DATETIME" | "TIMESTAMP" => {
            Timestamp::from(row.try_get_unchecked::<PrimitiveDateTime, _>(index)?.assume_utc()).to_string().into()
        }
        _ if kind.contains("INT") => super::number_or_flag(column, row.try_get_unchecked(index)?),
        _ => row.try_get_unchecked::<String, _>(index)?.into(),
    })
}
