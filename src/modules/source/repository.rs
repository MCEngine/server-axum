//! Every statement about mirrored artifacts.

use serde::Deserialize;

use crate::db::{Db, Error, insert, sql};
use crate::util::clock::Timestamp;

#[derive(Clone, Debug, Deserialize)]
pub struct MirrorRecord {
    pub id: String,
    pub source_type: String,
    pub source_ref: String,
    pub storage_key: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub sha256: String,
}

const MIRROR: &str = "select id, source_type, source_ref, storage_key, file_name, size_bytes, sha256 \
    from external_sources where storage_key is not null";

pub async fn add(
    db: &Db,
    new: &MirrorRecord,
    account_id: &str,
    server_id: Option<&str>,
    at: Timestamp,
) -> Result<(), Error> {
    let row = insert("external_sources")
        .set("id", &new.id)
        .set("account_id", account_id)
        .set("server_id", server_id)
        .set("source_type", &new.source_type)
        .set("source_ref", &new.source_ref)
        .set("storage_key", &new.storage_key)
        .set("file_name", &new.file_name)
        .set("size_bytes", new.size_bytes)
        .set("sha256", &new.sha256)
        .set("created_at", at);
    db.execute(row).await.map(drop)
}

/// A mirror that was made after `since`.
pub async fn find(db: &Db, id: &str, since: Timestamp) -> Result<Option<MirrorRecord>, Error> {
    db.fetch_optional(sql(MIRROR).push(" and id = ? and created_at > ?").bind(id).bind(since)).await
}

/// The bytes an account mirrored after `since`.
pub async fn used_bytes(db: &Db, account_id: &str, since: Timestamp) -> Result<i64, Error> {
    let mirrors = sql(MIRROR).push(" and account_id = ? and created_at > ?").bind(account_id).bind(since);
    Ok(db.fetch_all::<MirrorRecord>(mirrors).await?.iter().map(|mirror| mirror.size_bytes).sum())
}

pub async fn list_expired(db: &Db, since: Timestamp) -> Result<Vec<MirrorRecord>, Error> {
    db.fetch_all(sql(MIRROR).push(" and created_at <= ? order by created_at limit 100").bind(since)).await
}

pub async fn remove(db: &Db, id: &str) -> Result<(), Error> {
    db.execute(sql("delete from external_sources where id = ?").bind(id)).await.map(drop)
}
