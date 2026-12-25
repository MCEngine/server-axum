//! The universes of a realm, and the worlds in them. Every realm has the universe `main`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::realms::require_realm;
use crate::db::{self, Db, insert, is_unique_violation, sql, update};
use crate::error::{Error, Result};
use crate::modules::central::universe::no_such_world;
use crate::util::clock::Timestamp;

const MAIN: &str = "main";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Universe {
    pub id: String,
    pub realm_id: String,
    pub universe_name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Where a world is, and its name there. The name of its folder is another one.
#[derive(Serialize, Deserialize)]
pub struct WorldPlace {
    pub world_id: String,
    pub universe_id: String,
    pub realm_id: String,
    pub world_name: String,
}

const UNIVERSES: &str = "select u.id, u.realm_id, u.universe_name, u.created_at, u.updated_at from mcrealm_universes u";
const PLACES: &str = "select w.world_id, w.universe_id, u.realm_id, w.world_name from mcrealm_universe_worlds w \
    join mcrealm_universes u on u.id = w.universe_id";

pub async fn list(db: &Db) -> Result<Vec<Universe>> {
    let by_realm = " join mcrealm_realm_property p on p.realm_id = u.realm_id order by p.realm_name, u.universe_name";
    Ok(db.fetch_all(sql(UNIVERSES).push(by_realm)).await?)
}

pub async fn list_places(db: &Db) -> Result<Vec<WorldPlace>> {
    Ok(db.fetch_all(sql(PLACES).push(" order by u.realm_id, u.universe_name, w.world_name")).await?)
}

async fn find(db: &Db, id: &str) -> Result<Option<Universe>> {
    Ok(db.fetch_optional(sql(UNIVERSES).push(" where u.id = ?").bind(id)).await?)
}

/// Adds the universe that every realm has. Run it in the transaction that adds the realm.
pub async fn add_main(db: &Db, realm_id: &str, at: Timestamp) -> Result<(), db::Error> {
    add(db, &Uuid::new_v4().to_string(), realm_id, MAIN, at).await
}

async fn add(db: &Db, id: &str, realm_id: &str, name: &str, at: Timestamp) -> Result<(), db::Error> {
    let row = insert("mcrealm_universes")
        .set("id", id)
        .set("realm_id", realm_id)
        .set("universe_name", name)
        .set("created_at", at)
        .set("updated_at", at);
    db.execute(row).await.map(drop)
}

pub async fn create(db: &Db, id: &str, realm_id: &str, name: &str, at: Timestamp) -> Result<Universe> {
    require_realm(db, realm_id).await?;
    match add(db, id, realm_id, name, at).await {
        Err(error) if is_unique_violation(&error) => {
            return Err(match find(db, id).await? {
                Some(_) => Error::conflict("universe_exists", "A universe with this id already exists."),
                None => Error::conflict("universe_name_taken", "Another universe of this realm has this name."),
            });
        }
        result => result?,
    }
    find(db, id).await?.ok_or_else(no_such_universe)
}

pub async fn delete(db: &Db, realm_id: &str, id: &str) -> Result<()> {
    let tx = db.begin().await?;
    lock(&tx, id).await?;
    let universe = find(&tx, id).await?.filter(|universe| universe.realm_id == realm_id);
    if universe.ok_or_else(no_such_universe)?.universe_name == MAIN {
        return Err(Error::conflict("universe_is_main", "The main universe of a realm stays."));
    }
    let world = sql(PLACES).push(" where w.universe_id = ? limit 1").bind(id);
    if tx.fetch_optional::<WorldPlace>(world).await?.is_some() {
        return Err(Error::conflict("universe_not_empty", "This universe still has worlds."));
    }
    tx.execute(sql("delete from mcrealm_universes where id = ?").bind(id)).await?;
    Ok(tx.commit().await?)
}

/// Waits for the changes of this universe that are being written, so none adds a world to a
/// universe that is being deleted. MySQL has no reference that would refuse it.
async fn lock(tx: &Db, id: &str) -> Result<()> {
    let row = update("mcrealm_universes", sql("id = ?").bind(id)).set_to("updated_at", sql("updated_at"));
    if tx.execute(row).await? == 0 { Err(no_such_universe()) } else { Ok(()) }
}

/// Puts a world in a universe, and so out of any other.
pub async fn assign_world(db: &Db, id: &str, world_id: &str, name: &str, at: Timestamp) -> Result<()> {
    let tx = db.begin().await?;
    // Two servers that assign one world take turns on its row.
    let world = update("universe_worlds", sql("id = ?").bind(world_id)).set_to("updated_at", sql("updated_at"));
    if tx.execute(world).await? == 0 {
        return Err(no_such_world());
    }
    lock(&tx, id).await?;
    write_place(&tx, id, world_id, name, at).await.map_err(|error| {
        if is_unique_violation(&error) {
            return Error::conflict("world_name_taken", "Another world of this universe has this name.");
        }
        error.into()
    })?;
    Ok(tx.commit().await?)
}

/// No upsert: in MySQL it would write to the other world that has the name.
async fn write_place(tx: &Db, id: &str, world_id: &str, name: &str, at: Timestamp) -> Result<(), db::Error> {
    let place = update("mcrealm_universe_worlds", sql("world_id = ?").bind(world_id));
    if tx.execute(place.set("universe_id", id).set("world_name", name)).await? > 0 {
        return Ok(());
    }
    let place = insert("mcrealm_universe_worlds")
        .set("world_id", world_id)
        .set("universe_id", id)
        .set("world_name", name)
        .set("created_at", at);
    tx.execute(place).await.map(drop)
}

/// The universe of a world, and the name of the world in it.
pub async fn universe_of_world(db: &Db, world_id: &str) -> Result<(Universe, String)> {
    let place = db.fetch_optional::<WorldPlace>(sql(PLACES).push(" where w.world_id = ?").bind(world_id)).await?;
    let in_none = || Error::not_found("world_not_in_universe", "This world is in no universe.");
    let place = place.ok_or_else(in_none)?;
    Ok((find(db, &place.universe_id).await?.ok_or_else(in_none)?, place.world_name))
}

fn no_such_universe() -> Error {
    Error::not_found("universe_not_found", "No such universe.")
}
