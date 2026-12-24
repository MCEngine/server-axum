//! The kinds of realms a server knows.

use serde::{Deserialize, Serialize};

use crate::db::{Db, Error, insert, sql, update};
use crate::util::clock::Timestamp;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RealmType {
    pub id: i64,
    pub system_code: String,
    pub display_name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

const REALM_TYPES: &str = "select id, system_code, display_name, created_at, updated_at from mcrealm_realm_types";

pub async fn list(db: &Db) -> Result<Vec<RealmType>, Error> {
    db.fetch_all(sql(REALM_TYPES).push(" order by system_code")).await
}

/// Creates a type, or changes its display name. Realm types are never deleted, so every
/// step can stand alone.
pub async fn put(db: &Db, system_code: &str, display_name: &str, at: Timestamp) -> Result<RealmType, Error> {
    let find = || sql(REALM_TYPES).push(" where system_code = ?").bind(system_code);
    if let Some(held) = db.fetch_optional::<RealmType>(find()).await? {
        if held.display_name == display_name {
            return Ok(held);
        }
        let rename = update("mcrealm_realm_types", sql("id = ?").bind(held.id))
            .set("display_name", display_name)
            .set("updated_at", at);
        db.execute(rename).await?;
    } else {
        let row = insert("mcrealm_realm_types")
            .set("system_code", system_code)
            .set("display_name", display_name)
            .set("created_at", at)
            .set("updated_at", at)
            .or_update(&["system_code"], &["display_name", "updated_at"]);
        db.execute(row).await?;
    }
    db.fetch_one(find()).await
}
