//! Chest blocks: 27 slots of items at a block of a world.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::worlds::require_world;
use crate::db::{Db, Error, Sql, insert, sql};
use crate::error::{Error as ApiError, Result};
use crate::modules::central::mcrealm::leases;
use crate::util::clock::Timestamp;

/// A chest as the routes show it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chest {
    pub id: String,
    pub world_id: String,
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub contents: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct Block {
    pub world_id: String,
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

impl Block {
    fn condition(&self, statement: &str) -> Sql {
        sql(statement)
            .push(" where world_id = ? and x = ? and y = ? and z = ?")
            .bind(&self.world_id)
            .bind(self.x)
            .bind(self.y)
            .bind(self.z)
    }
}

const CHESTS: &str = "select id, world_id, x, y, z, contents, created_at, updated_at from universe_world_chest";

pub async fn find(db: &Db, block: &Block) -> Result<Option<Chest>, Error> {
    db.fetch_optional(block.condition(CHESTS)).await
}

/// Refuses a write to a world that another instance has loaded. A world without a live
/// lease, such as every world of MCMultiverse, is open to all. Run it in the transaction
/// of the write.
async fn require_not_loaded_elsewhere(tx: &Db, world_id: &str, server_id: Option<&str>, now: Timestamp) -> Result<()> {
    if let Some(server_id) = server_id
        && leases::lock(tx, world_id, server_id).await?
    {
        return Ok(());
    }
    match leases::locate(tx, world_id, now).await? {
        Some(_) => Err(ApiError::conflict("world_leased_elsewhere", "Another instance has this world loaded.")),
        None => Ok(()),
    }
}

pub async fn put(db: &Db, block: &Block, contents: &str, server_id: Option<&str>, at: Timestamp) -> Result<Chest> {
    require_world(db, &block.world_id).await?;
    let row = insert("universe_world_chest")
        .set("id", Uuid::new_v4().to_string())
        .set("world_id", &block.world_id)
        .set("x", block.x)
        .set("y", block.y)
        .set("z", block.z)
        .set("contents", contents)
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["world_id", "x", "y", "z"], &["contents", "updated_at"]);
    let tx = db.begin().await?;
    require_not_loaded_elsewhere(&tx, &block.world_id, server_id, at).await?;
    tx.execute(row).await?;
    let chest = tx.fetch_one(block.condition(CHESTS)).await?;
    tx.commit().await?;
    Ok(chest)
}

/// Removes a chest. Answers false when there was none.
pub async fn delete(db: &Db, block: &Block, server_id: Option<&str>, now: Timestamp) -> Result<bool> {
    let tx = db.begin().await?;
    require_not_loaded_elsewhere(&tx, &block.world_id, server_id, now).await?;
    let is_deleted = tx.execute(block.condition("delete from universe_world_chest")).await? > 0;
    tx.commit().await?;
    Ok(is_deleted)
}
