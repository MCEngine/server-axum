//! PostgreSQL.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde_json::Value as Json;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::types::Oid;
use sqlx::postgres::{
    PgArgumentBuffer, PgArguments, PgConnectOptions, PgPool, PgPoolOptions, PgRow, PgTypeInfo, Postgres,
};
use sqlx::query::Query;
use sqlx::{Encode, Error, Row, Type, TypeInfo, ValueRef};

use crate::config::Config;
use crate::db::value::Value;
use crate::util::clock::Timestamp;
use crate::util::js;

pub fn connect(config: &Config) -> Result<PgPool, Error> {
    let options = PgConnectOptions::from_str(&config.database_url)?;
    Ok(PgPoolOptions::new().max_connections(super::MAX_CONNECTIONS).connect_lazy_with(options))
}

pub fn bind(query: Query<'_, Postgres, PgArguments>, value: Value) -> Query<'_, Postgres, PgArguments> {
    match value {
        Value::Text(text) => query.bind(text.map(Untyped)),
        Value::Int(number) => query.bind(number),
        Value::Real(number) => query.bind(number),
        Value::Bool(flag) => query.bind(flag),
        Value::Time(at) => query.bind(at.map(Timestamp::utc)),
        Value::Json(json) => query.bind(json),
    }
}

/// Text that takes the type of the column it meets.
///
/// Declared as `text`, a comparison with a `char(26)` key would cast the column and
/// leave its index unused.
struct Untyped(String);

impl Type<Postgres> for Untyped {
    fn type_info() -> PgTypeInfo {
        PgTypeInfo::with_oid(Oid(0))
    }
}

impl Encode<'_, Postgres> for Untyped {
    fn encode_by_ref(&self, buffer: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <String as Encode<Postgres>>::encode_by_ref(&self.0, buffer)
    }
}

pub fn decode(row: &PgRow, index: usize, _column: &str) -> Result<Json, Error> {
    let raw = row.try_get_raw(index)?;
    if raw.is_null() {
        return Ok(Json::Null);
    }
    let kind = raw.type_info().name().to_owned();
    Ok(match kind.as_str() {
        "BOOL" => row.try_get::<bool, _>(index)?.into(),
        "INT2" => row.try_get::<i16, _>(index)?.into(),
        "INT4" => row.try_get::<i32, _>(index)?.into(),
        "INT8" => row.try_get::<i64, _>(index)?.into(),
        "FLOAT4" => js::json_number(row.try_get::<f32, _>(index)?.into()),
        "FLOAT8" => js::json_number(row.try_get(index)?),
        "TIMESTAMPTZ" => Timestamp::from(row.try_get::<DateTime<Utc>, _>(index)?).to_string().into(),
        // The binary form is a version byte and the text.
        "JSONB" => String::from_utf8_lossy(raw.as_bytes().map_err(Error::Decode)?.get(1..).unwrap_or_default()).into(),
        _ => row.try_get_unchecked::<String, _>(index)?.into(),
    })
}
