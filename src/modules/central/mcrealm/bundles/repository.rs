//! Which stored object is the current bundle of a world.

use serde::Deserialize;

use crate::db::{Db, Error, insert, sql};
use crate::modules::central::mcrealm::instances::leases;
use crate::storage::StoredObject;
use crate::util::clock::Timestamp;

#[derive(Clone, Debug, Deserialize)]
pub struct Bundle {
    pub world_id: String,
    pub storage_key: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub uploaded_by: String,
    pub updated_at: Timestamp,
}

pub enum Replaced {
    /// The bundle is the new one, and this is the key of the one before.
    Yes(Option<String>),
    /// The instance lost its lease, so another one may have a newer world.
    LeaseLost,
}

pub async fn current(db: &Db, world_id: &str) -> Result<Option<Bundle>, Error> {
    let bundle = "select world_id, storage_key, size_bytes, sha256, uploaded_by, updated_at \
        from mcrealm_world_bundles where world_id = ?";
    db.fetch_optional(sql(bundle).bind(world_id)).await
}

/// Makes an object the bundle of a world, if this instance still holds its lease.
pub async fn replace(
    db: &Db,
    world_id: &str,
    server_id: &str,
    new: &StoredObject,
    at: Timestamp,
) -> Result<Replaced, Error> {
    let row = insert("mcrealm_world_bundles")
        .set("world_id", world_id)
        .set("storage_key", &new.key)
        .set("size_bytes", new.size_bytes as i64)
        .set("sha256", &new.sha256)
        .set("uploaded_by", server_id)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["world_id"], &["storage_key", "size_bytes", "sha256", "uploaded_by", "updated_at"]);
    let tx = db.begin().await?;
    // The lock also makes a second upload wait, so each one finds the bundle before it.
    if !leases::lock(&tx, world_id, server_id).await? {
        return Ok(Replaced::LeaseLost);
    }
    let before = current(&tx, world_id).await?;
    tx.execute(row).await?;
    tx.commit().await?;
    Ok(Replaced::Yes(before.map(|bundle| bundle.storage_key)))
}
