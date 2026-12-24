//! Every statement about `central_api_keys`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer};

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

/// A stored key, without its public key.
#[derive(Clone, Debug, Deserialize)]
pub struct ApiKeyRecord {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "comma_separated")]
    pub scopes: Vec<String>,
    pub created_at: Timestamp,
    pub last_used_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
}

/// A key in force, with the public key its requests are verified against.
#[derive(Clone, Debug, Deserialize)]
pub struct ActiveApiKey {
    #[serde(flatten)]
    pub record: ApiKeyRecord,
    #[serde(deserialize_with = "base64_bytes")]
    pub public_key: Vec<u8>,
}

fn comma_separated<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    Ok(String::deserialize(deserializer)?.split(',').map(str::to_owned).collect())
}

fn base64_bytes<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
    STANDARD.decode(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}

/// Stores a key, unless its name is taken.
pub async fn insert_key(
    db: &Db,
    id: &str,
    name: &str,
    public_key: &[u8],
    scopes: &[String],
    at: Timestamp,
) -> Result<bool, Error> {
    let taken = sql("select id from central_api_keys where name = ?").bind(name);
    if db.fetch_optional::<serde_json::Value>(taken).await?.is_some() {
        return Ok(false);
    }
    let row = insert("central_api_keys")
        .set("id", id)
        .set("name", name)
        .set("public_key", STANDARD.encode(public_key))
        .set("scopes", scopes.join(","))
        .set("created_at", at);
    db.execute(row).await?;
    Ok(true)
}

pub async fn list(db: &Db) -> Result<Vec<ApiKeyRecord>, Error> {
    let columns = "id, name, scopes, created_at, last_used_at, revoked_at";
    db.fetch_all(sql(format!("select {columns} from central_api_keys order by name"))).await
}

pub async fn find_active(db: &Db, id: &str) -> Result<Option<ActiveApiKey>, Error> {
    let columns = "id, name, scopes, created_at, last_used_at, revoked_at, public_key";
    let query = sql(format!("select {columns} from central_api_keys where id = ? and revoked_at is null"));
    db.fetch_optional(query.bind(id)).await
}

/// Revokes the key in force with this name, if there is one.
pub async fn revoke(db: &Db, name: &str, at: Timestamp) -> Result<bool, Error> {
    let active = sql("name = ? and revoked_at is null").bind(name);
    Ok(db.execute(update("central_api_keys", active).set("revoked_at", at)).await? > 0)
}

pub async fn touch(db: &Db, id: &str, at: Timestamp) -> Result<(), Error> {
    db.execute(update("central_api_keys", sql("id = ?").bind(id)).set("last_used_at", at)).await.map(drop)
}
