//! Worlds, with one name each.

use serde::{Deserialize, Serialize};

use super::accounts::ensure_account;
use crate::db::{self, Db, Value, insert, is_unique_violation, sql, update};
use crate::error::{Error, Result};
use crate::modules::central::http::AccountKey;
use crate::util::clock::Timestamp;

/// A world as the routes show it. One without an owner belongs to the server.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub id: String,
    pub world_name: String,
    pub environment: String,
    /// `open` or `closed`. A closed world refuses access and keeps everything in it.
    pub status: String,
    /// Whether a player who dies here drops the items.
    #[serde(rename(deserialize = "is_drop_on_death"))]
    pub drop_on_death: bool,
    pub account_type: Option<String>,
    pub account_uuid: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct NewWorld {
    pub world_name: String,
    pub environment: &'static str,
    pub owner: Option<AccountKey>,
}

const WORLDS: &str = "select w.id, p.world_name, p.environment, p.status, p.is_drop_on_death, \
    w.account_type, w.account_uuid, w.created_at, p.updated_at from universe_worlds w join universe_world_property p on p.world_id = w.id";

/// Whether a text is the name of one folder. No part between dots is empty, so it is never
/// `..` and never hidden.
pub fn is_folder_name(name: &str) -> bool {
    let is_part = |part: &str| {
        !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    };
    name.split('.').all(is_part)
}

pub async fn list(db: &Db) -> Result<Vec<World>> {
    Ok(db.fetch_all(sql(WORLDS).push(" order by p.world_name")).await?)
}

/// Two names that differ only in case are one, as they are for the game server.
pub async fn find_by_name(db: &Db, name: &str) -> Result<World> {
    let world =
        db.fetch_optional(sql(WORLDS).push(" where lower(p.world_name) = ?").bind(name.to_ascii_lowercase())).await?;
    world.ok_or_else(no_such_world)
}

pub async fn require_world(db: &Db, id: &str) -> Result<World> {
    db.fetch_optional(sql(WORLDS).push(" where w.id = ?").bind(id)).await?.ok_or_else(no_such_world)
}

/// Creates or replaces a world, unless another one has its name.
pub async fn put(db: &Db, id: &str, world: NewWorld, at: Timestamp) -> Result<World> {
    let tx = db.begin().await?;
    write(&tx, id, &world, at).await.map_err(|error| {
        // Only the name can be taken: the world itself is written with an upsert.
        if is_unique_violation(&error) {
            return Error::conflict("world_name_taken", "Another world has this name.");
        }
        error.into()
    })?;
    let world = require_world(&tx, id).await?;
    tx.commit().await?;
    Ok(world)
}

async fn write(tx: &Db, id: &str, world: &NewWorld, at: Timestamp) -> Result<(), db::Error> {
    if let Some(owner) = &world.owner {
        ensure_account(tx, owner, at).await?;
    }
    let row = insert("universe_worlds")
        .set("id", id)
        .set("account_type", world.owner.as_ref().map(|owner| &owner.account_type))
        .set("account_uuid", world.owner.as_ref().map(|owner| &owner.account_uuid))
        .set("created_at", at)
        .set("updated_at", at)
        .or_update(&["id"], &["account_type", "account_uuid", "updated_at"]);
    tx.execute(row).await?;

    // No upsert here: in MySQL it would write to the other world that has the name.
    let property = update("universe_world_property", sql("world_id = ?").bind(id))
        .set("world_name", &world.world_name)
        .set("environment", world.environment)
        .set("updated_at", at);
    if tx.execute(property).await? > 0 {
        return Ok(());
    }
    let property = insert("universe_world_property")
        .set("world_id", id)
        .set("world_name", &world.world_name)
        .set("environment", world.environment)
        .set("created_at", at)
        .set("updated_at", at);
    tx.execute(property).await.map(drop)
}

/// Opens or closes a world.
pub async fn set_status(db: &Db, id: &str, status: &str, at: Timestamp) -> Result<World> {
    change(db, id, "status", status, at).await
}

pub async fn set_drop_on_death(db: &Db, id: &str, is_dropped: bool, at: Timestamp) -> Result<World> {
    change(db, id, "is_drop_on_death", is_dropped, at).await
}

async fn change(db: &Db, id: &str, column: &'static str, value: impl Into<Value>, at: Timestamp) -> Result<World> {
    let property = update("universe_world_property", sql("world_id = ?").bind(id));
    db.execute(property.set(column, value).set("updated_at", at)).await?;
    require_world(db, id).await
}

pub fn no_such_world() -> Error {
    Error::not_found("world_not_found", "No such world.")
}
