//! Leases: the instance that holds the lease of a world is the only one that loads it.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::liveness::stale_since;
use super::registry;
use crate::db::{self, Db, insert, sql, update};
use crate::error::{Error, Result};
use crate::modules::central::universe::require_world;
use crate::util::clock::Timestamp;

/// Where a world is loaded.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldLocation {
    pub world_id: String,
    pub server_id: String,
    pub host: String,
    pub port: i64,
    pub expires_at: Timestamp,
}

/// A lease as it is stored, with what its instance says of itself. Those are absent
/// without the instance, which only MySQL 8 allows.
#[derive(Clone, Debug, Deserialize)]
struct Lease {
    world_id: String,
    server_id: String,
    expires_at: Timestamp,
    host: Option<String>,
    port: Option<i64>,
    heartbeat_at: Option<Timestamp>,
}

impl Lease {
    /// Where the world is loaded, as long as the lease binds it: until it expires, or its
    /// instance stops beating.
    fn location(self, now: Timestamp) -> Option<WorldLocation> {
        let is_binding = self.expires_at > now && self.heartbeat_at? > stale_since(now);
        let Self { world_id, server_id, expires_at, host, port, .. } = self;
        is_binding.then_some(WorldLocation { world_id, server_id, host: host?, port: port?, expires_at })
    }
}

/// Gives this instance the lease of a world until `expires_at`, or renews it.
///
/// Other requests of the instance wait on its row, so that `max_worlds` holds, and those
/// for the world wait on the row of the lease.
pub async fn acquire(db: &Db, world_id: &str, server_id: &str, expires_at: Timestamp, now: Timestamp) -> Result<()> {
    require_world(db, world_id).await?;
    let is_renewal = find(db, world_id).await?.is_some_and(|lease| lease.server_id == server_id);

    let tx = db.begin().await?;
    if !registry::lock_running(&tx, server_id, now).await? {
        return Err(Error::not_found("instance_not_found", "No such running instance; register it first."));
    }
    // Leaves a lease that is there as it is, but locks it, so what is read next stays true.
    let create = insert("mcrealm_world_leases")
        .set("world_id", world_id)
        .set("server_id", server_id)
        .set("acquired_at", now)
        .set("expires_at", expires_at)
        .or_update(&["world_id"], &["world_id"]);
    tx.execute(create).await?;
    let lease = find(&tx, world_id).await?.ok_or(db::Error::RowNotFound)?;

    let mut take = update("mcrealm_world_leases", sql("world_id = ?").bind(world_id)).set("expires_at", expires_at);
    if lease.server_id != server_id {
        if let Some(holder) = lease.location(now) {
            return Err(Error::conflict("lease_held", "Another instance has this world loaded.")
                .with(json!({ "holder": holder })));
        }
        take = take.set("server_id", server_id).set("acquired_at", now);
    }
    tx.execute(take).await?;
    let instance = registry::find(&tx, server_id, now).await?;
    if !is_renewal && instance.loaded_worlds > instance.max_worlds {
        return Err(Error::conflict("instance_full", "This instance already has max_worlds worlds loaded."));
    }
    Ok(tx.commit().await?)
}

/// Prolongs the lease of this instance until `expires_at`, also one that expired, as long as
/// its row still names the instance: then no other instance had the world since. Answers
/// false when it does not, so what the instance has of the world may be old.
pub async fn renew(db: &Db, world_id: &str, server_id: &str, expires_at: Timestamp) -> Result<bool, db::Error> {
    let own = sql("world_id = ? and server_id = ?").bind(world_id).bind(server_id);
    let renew = update("mcrealm_world_leases", own).set("expires_at", expires_at);
    Ok(db.execute(renew).await? > 0)
}

async fn find(db: &Db, world_id: &str) -> Result<Option<Lease>, db::Error> {
    let lease = "select l.world_id, l.server_id, l.expires_at, i.host, i.port, i.heartbeat_at \
        from mcrealm_world_leases l left join mcrealm_instances i on i.server_id = l.server_id where l.world_id = ?";
    db.fetch_optional(sql(lease).bind(world_id)).await
}

/// The instance a world is loaded on now, if there is one.
pub async fn locate(db: &Db, world_id: &str, now: Timestamp) -> Result<Option<WorldLocation>, db::Error> {
    Ok(find(db, world_id).await?.and_then(|lease| lease.location(now)))
}

/// Ends the lease of this instance. Answers false when it held none.
pub async fn release(db: &Db, world_id: &str, server_id: &str) -> Result<bool, db::Error> {
    let release =
        sql("delete from mcrealm_world_leases where world_id = ? and server_id = ?").bind(world_id).bind(server_id);
    Ok(db.execute(release).await? > 0)
}

/// Keeps the lease of this instance as it is until the transaction ends. Answers false
/// when no lease of it is left.
pub async fn lock(tx: &Db, world_id: &str, server_id: &str) -> Result<bool, db::Error> {
    let own = sql("world_id = ? and server_id = ?").bind(world_id).bind(server_id);
    let lock = update("mcrealm_world_leases", own).set_to("expires_at", sql("expires_at"));
    Ok(tx.execute(lock).await? > 0)
}
