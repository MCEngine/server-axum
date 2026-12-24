//! Worlds, with one name each.

use serde::{Deserialize, Serialize};

use super::accounts::ensure_account;
use crate::db::{self, Db, insert, is_unique_violation, sql, update};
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

const WORLDS: &str = "select w.id, p.world_name, p.environment, p.status, w.account_type, w.account_uuid, \
    w.created_at, p.updated_at from universe_worlds w join universe_world_property p on p.world_id = w.id";

pub async fn list(db: &Db) -> Result<Vec<World>> {
    Ok(db.fetch_all(sql(WORLDS).push(" order by p.world_name")).await?)
}

pub async fn find_by_name(db: &Db, name: &str) -> Result<World> {
    let world = db.fetch_optional(sql(WORLDS).push(" where p.world_name = ?").bind(name)).await?;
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
    let change =
        update("universe_world_property", sql("world_id = ?").bind(id)).set("status", status).set("updated_at", at);
    db.execute(change).await?;
    require_world(db, id).await
}

fn no_such_world() -> Error {
    Error::not_found("world_not_found", "No such world.")
}
